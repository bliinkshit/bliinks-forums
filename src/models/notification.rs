// src/models/notification.rs
use serde::Serialize;

#[derive(Debug, Clone, Serialize, sqlx::Type, PartialEq, Eq)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
pub enum EventType {
    ThreadReply,
    QuoteMention,
}

#[derive(Debug, Serialize)]
pub struct NotificationActor {
    pub actor_id: String,
    pub actor_username: String,
    pub actor_color: Option<String>,
    pub post_id: i64,
}

#[derive(Debug, Serialize)]
pub struct NotificationBucket {
    pub id: i64,
    pub event_type: EventType,
    pub thread_id: i64,
    pub thread_title: String,
    pub category_slug: String,
    pub read_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub actors: Vec<NotificationActor>,
}
