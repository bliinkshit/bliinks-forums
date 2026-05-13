// src/db/models.rs
use serde::Serialize;
use sqlx::FromRow;

#[derive(Debug, Clone, FromRow, Serialize)]
pub struct User {
    pub id:           String,
    pub username:     String,
    pub display_name: Option<String>,
    pub color:        Option<String>,
    pub picture_url:  Option<String>,
    pub date_created: String,
    pub created_at:   String,
    pub deleted_at:   Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct OAuthTokens {
    pub user_id:            String,
    pub access_token_enc:   String,
    pub refresh_token_enc:  String,
    pub access_expires_at:  i64,
    pub refresh_expires_at: i64,
    pub updated_at:         i64,
}
