-- チャット相手の端末と、その持ち主
CREATE TABLE peers (
    endpoint_id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    display_name TEXT NOT NULL
);