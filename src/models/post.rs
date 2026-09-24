// src/models/post.rs

use serde::{Deserialize, Serialize};

use super::title::ResolvedTitle;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Post {
    pub id: i64,
    pub category_id: i64,
    pub parent_id: Option<i64>,
    pub author_id: String,
    pub title: Option<String>,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub is_locked: bool,
    pub is_pinned: bool,
    pub quoted_post_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct PostSummary {
    pub id: i64,
    pub category_id: i64,
    pub author_id: String,
    pub author_username: String,
    pub author_display_name: Option<String>,
    pub author_picture: Option<String>,
    pub author_role: i64,
    pub author_color: Option<String>,
    pub author_signature: Option<String>,
    pub title: String,
    pub body: String,
    pub reply_count: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub is_locked: bool,
    pub is_pinned: bool,
    pub last_post_at: String,
    pub last_post_color: String,
    pub last_post_username: String,
    pub last_post_display_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostWithAuthor {
    pub id: i64,
    pub category_id: i64,
    pub parent_id: Option<i64>,
    pub author_id: String,
    pub author_username: String,
    pub author_display_name: Option<String>,
    pub author_picture: Option<String>,
    pub author_role: i64,
    pub title: Option<String>,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub is_locked: bool,
    pub is_pinned: bool,
    pub author_color: Option<String>,
    pub author_signature: Option<String>,
    pub author_avatar_path: Option<String>,
    pub author_joined: Option<String>,
    pub author_total: i64,
    pub author_title: Option<ResolvedTitle>,
    pub edited_by_username: Option<String>,
    pub quoted_post_id: Option<i64>,
    pub quoted_author_username: Option<String>,
    pub quoted_body: Option<String>,
    pub quoted_deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuotedPost {
    pub id: i64,
    pub author_username: String,
    pub body: String,
    pub deleted: bool,
}
