use serde::{Deserialize, Serialize};
// use tauri::State;
use std::sync::Mutex;

const MAIN_URL: &str ="https://main.winmirei.com";

pub struct ApiState {
    pub client: reqwest::Client,
    pub token: Mutex<Option<String>>,
    pub user_id: Mutex<Option<String>>,
}

impl ApiState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            token: Mutex::new(None),
            user_id: Mutex::new(None),
        }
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
    let res = state
        .client
        .post(format!("{MAIN_URL}/login"))
        .json(&LoginRequest {user_id: user_id.clone(), password, endpoint_id})
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if res.status() == reqwest::StatusCode::UNAUTHORIZED {
        return  Err("IDかパスワードが異なります".to_string());
    }
    if !res.status().is_success() {
        return Err(format!("サーバーエラー: {}", res.status()));
    }

    let body = res.json::<LoginResponse>().await.map_err(|e| e.to_string())?;
    *state.token.lock().unwrap() = Some(body.token);
    *state.user_id.lock().unwrap() = Some(user_id);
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

#[tauri::command]
pub async fn get_user(
    state: tauri::State<'_, ApiState>,
    user_id: String,
) -> Result<UserInfo, String> {

    let token = state
        .token
        .lock()
        .unwrap()
        .clone()
        .ok_or("ログインしていません".to_string())?;

    let res = state
        .client
        .get(format!("{MAIN_URL}/users/{user_id}"))
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| e.to_string())?;


    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("ユーザーが見つかりません。IDが間違っています。".to_string());
    }

    if res.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err("認証時間が過ぎました。再ログインしてください。".to_string());
    }

    if !res.status().is_success() {
        return Err(format!("サーバーエラー: {}", res.status()));
    }

    let user = res.json::<UserInfo>().await.map_err(|e| e.to_string())?;
    Ok(user)
}

#[tauri::command]
pub fn logout(state: tauri::State<'_, ApiState>) {
    *state.token.lock().unwrap() = None;
    *state.user_id.lock().unwrap() = None;
}