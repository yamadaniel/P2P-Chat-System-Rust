use serde::{Deserialize, Serialize};
use tauri::State;
use std::sync::Mutex;

const MAIN_URL: &str ="https://main.winmirei.com";

pub struct ApiState {
    pub client: reqwest::Client,
    pub token: Mutex<Option<String>>,
}

impl ApiState {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
            token: Mutex::new(None),
        }
    }
}

#[derive(Serialize)]
struct LoginRequest {
    user_id: String,
    password: String,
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
) -> Result<(), String> {
    let res = state
        .client
        .post(format!("{MAIN_URL}/login"))
        .json(&LoginRequest {user_id, password})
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
    Ok(())
}
    


#[tauri::command]
pub async fn register (
    state: tauri::State<'_, ApiState>,
    p2p: tauri::State<'_, crate::p2p::P2p>,
    display_name: String,
    password: String,
    user_id: String,
) -> Result<(), String> {
    let endpoint_id = p2p.endpoint.id().to_string();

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
        return Err("IDが重複しています。別のIDを選択してください".to_string());
    }

    if !res.status().is_success() {
        return Err(format!("サーバーエラー: {}", res.status()));
    }

    Ok(())
    
}