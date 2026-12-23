use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};
use std::path::Path;

use crate::history;

// 会話の履歴。端末の中だけに保存する
#[derive(Debug, Clone)]
pub struct History {
    pool: SqlitePool,
}

impl History {
    // DBファイルを開く。なければ作り、表も用意する
    pub async fn open(path: &Path) -> anyhow::Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let pool = SqlitePool::connect_with(options).await?;
        sqlx::migrate!().run(&pool).await?;
        Ok(Self { pool })
    }

    // メッセージを1件保存する
    pub async fn save(&self, peer_id: &str, text: &str, is_mine: bool) -> Result<(), sqlx::Error> {
        sqlx::query("INSERT INTO messages (peer_id, text, is_mine) VALUES ($1, $2, $3)")
            .bind(peer_id)
            .bind(text)
            .bind(is_mine)
            .execute(&self.pool)
            .await?;
        Ok(())
        
    }
}

// 送信に成功したメッセージを保存する
#[tauri::command]
pub async fn save_sent(
    history: tauri::State<'_, History>,
    peer_id: String,
    text: String,
) -> Result<(), String> {
    history
        .save(&peer_id, &text, true)
        .await
        .map_err(|e| e.to_string())
}