CREATE TABLE IF NOT EXISTS users (
    id           TEXT PRIMARY KEY NOT NULL,
    username     TEXT NOT NULL UNIQUE,
    display_name TEXT,
    color        TEXT,
    picture_url  TEXT,
    date_created TEXT NOT NULL,
    created_at   TEXT NOT NULL,
    deleted_at   TEXT
);

CREATE TABLE IF NOT EXISTS oauth_tokens (
    user_id             TEXT    PRIMARY KEY NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    access_token_enc    TEXT    NOT NULL,
    refresh_token_enc   TEXT    NOT NULL,
    access_expires_at   INTEGER NOT NULL,
    refresh_expires_at  INTEGER NOT NULL,
    updated_at          INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id         TEXT    PRIMARY KEY NOT NULL,
    data       TEXT    NOT NULL DEFAULT '{}',
    expires_at INTEGER NOT NULL,
    user_id    TEXT
);
CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id);
