// src/models/category.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Category {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub position: i64,
    pub created_at: String,
    pub parent_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct CategorySummary {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub position: i64,
    pub created_at: String,
    pub parent_id: Option<i64>,
    pub last_thread_title: Option<String>,
    pub last_thread_id: Option<i64>,
    pub last_post_username: Option<String>,
    pub last_post_display_name: Option<String>,
    pub last_post_color: Option<String>,
    pub last_post_at: Option<String>,
    pub thread_count: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SubcategorySummary {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub position: i64,
    pub last_thread_title: Option<String>,
    pub last_thread_id: Option<i64>,
    pub last_post_username: Option<String>,
    pub last_post_display_name: Option<String>,
    pub last_post_color: Option<String>,
    pub last_post_at: Option<String>,
    pub thread_count: Option<i64>,
}
