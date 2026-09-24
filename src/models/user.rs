// src/models/user.rs

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub picture: Option<String>,
    pub is_admin: bool,
    pub color: Option<String>,
    pub avatar_path: Option<String>,
    pub created_at: String,
    pub signature: Option<String>,
    pub role_id: Option<i64>,
    pub post_count: Option<i64>,
    pub title_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionUser {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub picture: Option<String>,
    pub is_admin: bool,
    pub color: Option<String>,
    pub avatar_path: Option<String>,
    pub signature: Option<String>,
    pub role_id: Option<i64>,
    pub title_id: Option<i64>,
}

impl SessionUser {
    pub fn effective_role_id(&self) -> Option<i64> {
        Some(self.role_id.unwrap_or(1))
    }
}

impl From<User> for SessionUser {
    fn from(u: User) -> Self {
        Self {
            id: u.id,
            username: u.username,
            display_name: u.display_name,
            picture: u.picture,
            is_admin: u.is_admin,
            color: u.color,
            avatar_path: u.avatar_path,
            signature: u.signature,
            role_id: u.role_id,
            title_id: u.title_id,
        }
    }
}
