use axum::{Router, extract::State, http::StatusCode, routing::get};
use std::{collections::HashMap, sync::{Arc, Mutex}};
use argon2::{
    Argon2, password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng}
};
use axum::{Json, routing::post};
use serde::{Deserialize, Serialize};
use jsonwebtoken::{encode, EncodingKey, Header};
use std::time::{SystemTime, UNIX_EPOCH};
use axum::extract::Path;
use axum::http::{HeaderMap, header::AUTHORIZATION};
use jsonwebtoken::{decode, DecodingKey, Validation};
use std::time::{Duration, Instant};
use sqlx::PgPool;

// 登録のリクエスト
#[derive(Deserialize)]
struct RegisterRequest {
    user_id: String,
    display_name: String,
    password: String,
    endpoint_id: String,
}

// アプリの状態管理
#[derive(Clone)]
struct AppState {
    pool: PgPool,
    online: Arc<Mutex<HashMap<String, Instant>>>,
    jwt_secret: String,
    read_only: bool,
}

// ログインリクエスト
#[derive(Deserialize)]
struct LoginRequest {
    user_id: String,
    password: String,
    endpoint_id: String,
}

// ログイン成功時のレスポンス(JWT)
#[derive(Serialize)]
struct LoginResponse {
    token: String,
}

// JWTの中身。sub=ユーザーID, exp=有効期限(UNIX秒)
#[derive(Serialize, Deserialize)]
struct Claims {
    sub: String,
    exp: usize,
}

// ユーザー情報取得(GET /users/{user_id})のレスポンス
#[derive(Serialize)]
struct UserResponse {
    user_id: String,
    display_name: String,
    endpoint_ids: Vec<String>,
    online: bool,
}

// 最後のheartbeatから60秒以内ならオンラインとみなす
const ONLINE_TIMEOUT: Duration = Duration::from_secs(60);

// メイン
#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    dotenvy::dotenv().ok();

    // LYNQ_JWT_SECRETが未設定ならpanicして起動を中止する 
    let jwt_secret = std::env::var("LYNQ_JWT_SECRET").expect("LYNQ_JWT_SECRETが未設定");

    let read_only = std::env::var("LYNQ_READ_ONLY").is_ok_and(|v| v == "true");

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URLが未設定");
    let pool = PgPool::connect(&database_url).await.expect("DBに接続できない");

    if !read_only {
        sqlx::migrate!().run(&pool).await.expect("マイグレーション失敗");
    }

    // 全ハンドラで共有する状態を作る
    // Arc: 複数のリクエスト(スレッド)から同じデータを参照するため
    // Mutex: 同時に書き換えられないようにロックするため
    let state = AppState {
        pool,
        online: Arc::new(Mutex::new(HashMap::new())),
        read_only,
        jwt_secret,
    };

    
    let app = Router::new()
        .route("/health", get(health))
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/users/{user_id}", get(get_user))
        .route("/devices/{endpoint_id}", get(get_user_by_device))
        .route("/me/heartbeat", post(heartbeat))
        .with_state(state);

    // 全てのネットワークインターフェースのポート8080で待ち受ける
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    tracing::info!("listening on 0.0.0.0:8080");
    axum::serve(listener, app).await.unwrap();
}

async fn health() -> StatusCode {
    StatusCode::OK
}

async fn register (
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> StatusCode {
    if state.read_only {
        return StatusCode::FORBIDDEN;
    }

    if req.user_id.is_empty() || req.password.len() < 8 {
        return StatusCode::BAD_REQUEST;
    }
    
    // ソルトを作成する
    let salt = SaltString::generate(&mut OsRng);
    
    // ハッシュ化したpasswordにはソルトを付与する
    let password_hash = match Argon2::default().hash_password(req.password.as_bytes(), &salt) {
        Ok(hash) => hash.to_string(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR,
    };

    let result = sqlx::query(
        "INSERT INTO users (user_id, display_name, password_hash) VALUES ($1, $2, $3)",
    )
    .bind(&req.user_id)
    .bind(&req.display_name)
    .bind(&password_hash)
    .execute(&state.pool)
    .await;

    match result {
        Ok(_) => {}
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => return StatusCode::CONFLICT,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR,
    }

    match upsert_device(&state.pool, &req.user_id,&req.endpoint_id).await {
        Ok(_) => StatusCode::CREATED,
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

// ログイン: パスワードが合っていればJWTを発行して返す
async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, StatusCode> {
    // 保存済みのパスワードハッシュを取り出す
    // ブロック内でロックを取り、値をcloneしたらすぐにロックを解放する
    // (重いArgon2の検証中に他のリクエストを待たせないため)
    let password_hash = sqlx::query_scalar::<_, String>(
        "SELECT password_hash FROM users WHERE user_id = $1",
    )
    .bind(&req.user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    // ユーザーが存在しない場合も401を返す
    // (存在するユーザーIDかどうかを外部に知られないようにするため)
    .ok_or(StatusCode::UNAUTHORIZED)?;

    // ハッシュ文字列を解析する(ソルトやパラメータもこの中に含まれている)
    let parsed = PasswordHash::new(&password_hash).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    // 入力されたパスワードが保存済みハッシュと一致するか検証する
    if Argon2::default()
        .verify_password(req.password.as_bytes(), &parsed)
        .is_err()
    {
        return Err(StatusCode::UNAUTHORIZED);
    }

    if !state.read_only {
        upsert_device(&state.pool, &req.user_id, &req.endpoint_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    }

    // JWTの中身を作る。有効期限は現在時刻から7日後(UNIX秒)
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as usize;
    let claims = Claims {
        sub: req.user_id,
        exp: now + 60 * 60 * 24 * 7,
    };

    // サーバーの秘密鍵で署名してJWTを作る(アルゴリズムはデフォルトのHS256)
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(LoginResponse { token }))
}

fn verify_token(headers: &HeaderMap, secret: &str) -> Result<String, StatusCode> {
    let value = headers
        .get(AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let token = value
        .strip_prefix("Bearer ")
        .ok_or(StatusCode::UNAUTHORIZED)?;

    let data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| StatusCode::UNAUTHORIZED)?;

    Ok(data.claims.sub)
}

async fn heartbeat(State(state): State<AppState>, headers: HeaderMap) -> StatusCode {
    let user_id = match verify_token(&headers, &state.jwt_secret) {
        Ok(id) => id,
        Err(code) => return code,
    };

    state.online.lock().unwrap().insert(user_id, Instant::now());
    StatusCode::NO_CONTENT
}

async fn get_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> Result<Json<UserResponse>, StatusCode> {
    verify_token(&headers, &state.jwt_secret)?;
    find_user(&state, user_id).await
}

// 端末のEndpointIdから、その持ち主を返す
async fn get_user_by_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(endpoint_id): Path<String>,
) -> Result<Json<UserResponse>, StatusCode> {
    verify_token(&headers, &state.jwt_secret)?;

    let user_id = sqlx::query_scalar::<_, String>(
        "SELECT user_id FROM devices WHERE endpoint_id = $1",
    )
    .bind(&endpoint_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    find_user(&state, user_id).await
}

// ユーザーの表示名・全端末・オンライン状態をまとめる
async fn find_user(state: &AppState, user_id: String) -> Result<Json<UserResponse>, StatusCode> {

    let display_name = sqlx::query_scalar::<_, String>(
        "SELECT display_name FROM users WHERE user_id = $1",
    )
    .bind(&user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    // 最近使った端末から順に全部取る
    let endpoint_ids = sqlx::query_scalar::<_, String>(
        "SELECT endpoint_id FROM devices WHERE user_id = $1 ORDER BY last_seen DESC",
    )
    .bind(&user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    let online = {
        let online = state.online.lock().unwrap();
        match online.get(&user_id) {
            Some(last) => last.elapsed() < ONLINE_TIMEOUT,
            None => false,
        }
    };

    Ok(Json(UserResponse {
        user_id,
        display_name,
        endpoint_ids,
        online,
    }))
}

// 端末を登録する。既にある端末なら持ち主と最終接続日時を更新する
async fn upsert_device(
    pool: &PgPool,
    user_id: &str,
    endpoint_id: &str
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO devices (user_id, endpoint_id) VALUES ($1, $2)
         ON CONFLICT (endpoint_id) DO UPDATE SET user_id = EXCLUDED.user_id, last_seen = now()",
    )
    .bind(user_id)
    .bind(endpoint_id)
    .execute(pool)
    .await?;
    
    Ok(())
}