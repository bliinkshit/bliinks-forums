CREATE TABLE notification_buckets (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    recipient_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    event_type  TEXT NOT NULL CHECK (event_type IN ('thread_reply', 'quote_mention')),
    thread_id   INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    read_at     TEXT,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at  TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (recipient_id, event_type, thread_id)
);

CREATE TABLE notification_actors (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    bucket_id   INTEGER NOT NULL REFERENCES notification_buckets(id) ON DELETE CASCADE,
    actor_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    post_id     INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (bucket_id, actor_id)
);

CREATE INDEX idx_notification_buckets_recipient ON notification_buckets(recipient_id, read_at);
CREATE INDEX idx_notification_actors_bucket ON notification_actors(bucket_id);
