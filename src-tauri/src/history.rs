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

    // 相手の全端末と表示名を覚える。すでにある端末なら新しい内容に書き換える
    pub async fn save_peer(
        &self,
        user_id: &str,
        display_name: &str,
        endpoint_ids: &[String],
    ) -> Result<(), sqlx::Error> {
        for endpoint_id in endpoint_ids {
            sqlx::query(
                "INSERT INTO peers (endpoint_id, user_id, display_name) VALUES ($1, $2, $3)
                 ON CONFLICT (endpoint_id) DO UPDATE
                 SET user_id = excluded.user_id, display_name = excluded.display_name",
            )
            .bind(endpoint_id)
            .bind(user_id)
            .bind(display_name)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    // 履歴にあるのに、持ち主がまだ分からない端末
    pub async fn unknown_peers(&self) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar::<_, String>(
            "SELECT DISTINCT peer_id FROM messages
             WHERE peer_id NOT IN (SELECT endpoint_id FROM peers)",
        )
        .fetch_all(&self.pool)
        .await
    }

    // チャット相手の一覧。最後にやり取りした順
    pub async fn peers(&self) -> Result<Vec<PeerItem>, sqlx::Error> {
        sqlx::query_as::<_, PeerItem>(
            "SELECT p.user_id, p.display_name, m.text, m.is_mine, m.created_at
             FROM messages m
             JOIN peers p ON p.endpoint_id = m.peer_id
             WHERE m.id IN (
                 SELECT MAX(m2.id) FROM messages m2
                 JOIN peers p2 ON p2.endpoint_id = m2.peer_id
                 GROUP BY p2.user_id
             )
             ORDER BY m.id DESC",
        )
        .fetch_all(&self.pool)
        .await
    }

    // 覚えている端末のID。サーバーに聞けないときに使う
    pub async fn peer_endpoints(&self, user_id: &str) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar::<_, String>("SELECT endpoint_id FROM peers WHERE user_id = $1")
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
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

// 画面に渡すチャット相手1人分。textとcreated_atは最後のメッセージのもの
#[derive(Serialize, sqlx::FromRow)]
pub struct PeerItem {
    user_id: String,
    display_name: String,
    text: String,
    is_mine: bool,
    created_at: i64,
}

// チャット相手の一覧を画面に渡す（端末の中だけを見る。通信しない）
#[tauri::command]
pub async fn list_peers(history: tauri::State<'_, History>) -> Result<Vec<PeerItem>, String> {
    history.peers().await.map_err(|e| e.to_string())
}

// 覚えている端末のIDを画面に渡す（サーバーに届かないとき用）
#[tauri::command]
pub async fn peer_endpoints(
    history: tauri::State<'_, History>,
    user_id: String,
) -> Result<Vec<String>, String> {
    history.peer_endpoints(&user_id).await.map_err(|e| e.to_string())
}