use serde::{Deserialize, Serialize};
// use tauri::State;
use std::sync::Mutex;
use tauri::Manager;

use crate::history::History;

const MAIN_URL: &str ="https://main.winmirei.com";
const SUB_URL: &str ="https://sub.winmirei.com";

// ファイルに保存するログイン情報
#[derive(Serialize, Deserialize)]
struct Session {
    token: String,
    user_id: String,
}

pub struct ApiState {
    pub client: reqwest::Client,
    pub token: Mutex<Option<String>>,
    pub user_id: Mutex<Option<String>>,
    session_path: std::path::PathBuf,
}

impl ApiState {
    pub fn new(session_path: std::path::PathBuf) -> Self {
        // 保存済みのログイン情報を読む。ない・壊れている場合は未ログイン扱い
        let saved = std::fs::read_to_string(&session_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Session>(&s).ok());

        let (token, user_id) = match saved {
            Some(s) => (Some(s.token), Some(s.user_id)),
            None => (None, None),
        };

        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap(),
            token: Mutex::new(token),
            user_id: Mutex::new(user_id),
            session_path,
        }
    }

    // ログイン情報をメモリとファイルの両方から消す
    fn clear_session(&self) {
        *self.token.lock().unwrap() = None;
        *self.user_id.lock().unwrap() = None;
        let _ = std::fs::remove_file(&self.session_path);
    }
}

#[derive(Serialize)]
struct LoginRequest {
    user_id: String,
    password: String,
    endpoint_id: String,
}

#[derive(Deserialize)]
struct LoginResponse {
    token: String,
}

#[derive(Serialize)]
struct RegisterRequest {
    user_id: String,
    display_name: String,
    password: String,
    endpoint_id: String,
}



#[tauri::command] 
pub async fn login(
    state: tauri::State<'_, ApiState>,
    user_id: String,
    password: String,
    p2p: tauri::State<'_, crate::p2p::P2p>,
) -> Result<(), String> {
    let endpoint_id: String = p2p.endpoint.id().to_string();
    let req = LoginRequest { user_id: user_id.clone(), password, endpoint_id };
    let res = send_with_fallback(|base| {
        state.client.post(format!("{base}/login")).json(&req)
    })
    .await?;

    if res.status() == reqwest::StatusCode::UNAUTHORIZED {
        return  Err("IDかパスワードが異なります".to_string());
    }
    if !res.status().is_success() {
        return Err(format!("サーバーエラー: {}", res.status()));
    }

    let body = res.json::<LoginResponse>().await.map_err(|e| e.to_string())?;
    let token = body.token;
    // 次回起動時のために保存する。失敗しても今回のログインは続ける
    let session = Session { token: token.clone(), user_id: user_id.clone() };
    if let Ok(json) = serde_json::to_string(&session) {
        let _ = std::fs::write(&state.session_path, json);
    }
    *state.token.lock().unwrap() = Some(token.clone());
    *state.user_id.lock().unwrap() = Some(user_id);

    // ログイン後すぐにオンラインにする→これがないとログインしてから最大30秒はオフライン状態になる
    let _ = send_with_fallback(|base| {
        state.client.post(format!("{base}/me/heartbeat")).bearer_auth(&token)
    })
    .await;
    
    Ok(())
}

#[tauri::command]
pub fn current_user(state: tauri::State<'_, ApiState>) -> Option<String> {
    state.user_id.lock().unwrap().clone()
}
    


#[tauri::command]
pub async fn register (
    state: tauri::State<'_, ApiState>,
    p2p: tauri::State<'_, crate::p2p::P2p>,
    display_name: String,
    password: String,
    user_id: String,
) -> Result<(), String> {
    let endpoint_id: String = p2p.endpoint.id().to_string();

    let res = state
        .client
        .post(format!("{MAIN_URL}/register"))
        .json(&RegisterRequest { user_id, display_name, password, endpoint_id })
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if res.status() == reqwest::StatusCode::BAD_REQUEST {
        return Err("不正なリクエスト".to_string());
    }

    if res.status() == reqwest::StatusCode::CONFLICT {
        return Err("IDが重複しています。別のIDを選択してください。".to_string());
    }

    if !res.status().is_success() {
        return Err(format!("サーバーエラー: {}", res.status()));
    }

    Ok(())
    
}


#[derive(Serialize, Deserialize)]
pub struct UserInfo {
    user_id: String,
    display_name: String,
    endpoint_ids: Vec<String>,
    online: bool,
    
}

// サーバーにユーザーを問い合わせる。見つからなければNone
async fn fetch_user(state: &ApiState, path: &str) -> Result<Option<UserInfo>, String> {
    let token = state
        .token
        .lock()
        .unwrap()
        .clone()
        .ok_or("ログインしていません".to_string())?;

    let res = send_with_fallback(|base| {
        state.client.get(format!("{base}{path}")).bearer_auth(&token)
    })
    .await?;

    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }

    if res.status() == reqwest::StatusCode::UNAUTHORIZED {
        state.clear_session();
        return Err("認証時間が過ぎました。再ログインしてください。".to_string());
    }

    if !res.status().is_success() {
        return Err(format!("サーバーエラー: {}", res.status()));
    }

    let user = res.json::<UserInfo>().await.map_err(|e| e.to_string())?;
    Ok(Some(user))
}

#[tauri::command]
pub async fn get_user(
    state: tauri::State<'_, ApiState>,
    history: tauri::State<'_, History>,
    user_id: String,
) -> Result<UserInfo, String> {
    let user = fetch_user(&state, &format!("/users/{user_id}"))
        .await?
        .ok_or("ユーザーが見つかりません。IDが間違っています。".to_string())?;

    // 一覧に名前を出せるように覚えておく。失敗しても検索は続ける
    let _ = history
        .save_peer(&user.user_id, &user.display_name, &user.endpoint_ids)
        .await;
    Ok(user)
}

// 持ち主のわからない端末をサーバーに聞いて覚える。一人でも増えたらtrue
#[tauri::command]
pub async fn resolve_peers(
    state: tauri::State<'_, ApiState>,
    history: tauri::State<'_, History>,
) -> Result<bool, String> {
    let ids = history.unknown_peers().await.map_err(|e| e.to_string())?;
    let mut found = false;
    for id in ids {
        // 通信に失敗したら、残りも失敗するはずなので?でやめる
        if let Some(user) = fetch_user(&state, &format!("/devices/{id}")).await? {
            history
                .save_peer(&user.user_id, &user.display_name, &user.endpoint_ids)
                .await
                .map_err(|e| e.to_string())?;
            found = true;
        }
    }
    Ok(found)
}


#[tauri::command]
pub fn logout(state: tauri::State<'_, ApiState>) {
    state.clear_session();
}

// 30秒ごとにオンライン状態をサーバーへ知らせる。アプリ起動時に1回だけ起動する
pub async fn heartbeat_loop(app: tauri::AppHandle) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
    loop {
        interval.tick().await;

        let state = app.state::<ApiState>();

        // ログインしていなければ送らない
        let token = state.token.lock().unwrap().clone();
        let Some(token) = token else { continue };

        // 失敗しても次の30秒でまた送るので、結果は無視する
        let _ = send_with_fallback(|base| {
            state.client.post(format!("{base}/me/heartbeat")).bearer_auth(&token)
        })
        .await;
    }
}

// mainに送り、届かない・5xxならsubに送りなおす
async fn send_with_fallback<F>(build: F) -> Result<reqwest::Response, String> 
where 
    F: Fn(&str) -> reqwest::RequestBuilder,
{

    if let Ok(res) = build(MAIN_URL).send().await {
        if !res.status().is_server_error() {
            return Ok(res);
        }
    }
    build(SUB_URL).send().await.map_err(|e| e.to_string())

}