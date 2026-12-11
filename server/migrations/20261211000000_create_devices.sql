-- 1ユーザーに複数負端末を持たせるための端末表
CREATE TABLE devices (
    id BIGSERIAL PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(user_id) ON DELETE CASCADE,
    endpoint_id TEXT NOT NULL UNIQUE,
    last_seen TIMESTAMPTZ NOT NULL DEFAULT now(),
);

-- 既存ユーザーのEndpoinIdを端末表へ移す
INSERT INTO devices(user_id, endpoint_id)
SELECT user_id, endpoint_id FROM users;
ON CONFLICT (endpoint_id) DO NOTHING;

ALTER TABLE users DROP COLUMN endpoint_id;