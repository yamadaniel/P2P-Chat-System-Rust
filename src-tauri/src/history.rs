use sqlx::sqlite::{SqliteConnectOptions, SqlitePool};
use std::path::Path;
use serde::Serialize;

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

    // 指定した端末との会話を、古い順に最大200件読む
    pub async fn load(&self, peer_ids: &[String]) -> anyhow::Result<Vec<HistoryItem>> {
        let ids = serde_json::to_string(peer_ids)?;
        let items = sqlx::query_as::<_, HistoryItem>(
            "SELECT text, is_mine, created_at FROM (
                SELECT * FROM messages
                WHERE peer_id IN (SELECT value FROM json_each($1))
                ORDER BY id DESC LIMIT 200
            ) ORDER BY id",
        )
        .bind(ids)
        .fetch_all(&self.pool)
        .await?;
    Ok(items)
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

// 画面に渡す履歴1件分
#[derive(Serialize, sqlx::FromRow)]
pub struct HistoryItem {
    text: String,
    is_mine: bool,
    created_at: i64,
}

// 相手の全端末との履歴を画面に渡す
#[tauri::command]
pub async fn load_history(
    history: tauri::State<'_, History>,
    peer_ids: Vec<String>,
) -> Result<Vec<HistoryItem>, String> {
    history.load(&peer_ids).await.map_err(|e| e.to_string())
}
