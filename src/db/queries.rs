// src/db/queries.rs
use sqlx::SqlitePool;

use crate::error::AppError;
use super::models::{OAuthTokens, User};

pub async fn upsert_user(
    pool:         &SqlitePool,
    id:           &str,
    username:     &str,
    display_name: Option<&str>,
    color:        Option<&str>,
    picture_url:  Option<&str>,
    date_created: &str,
    now:          &str,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO users (id, username, display_name, color, picture_url, date_created, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET
             username     = excluded.username,
             display_name = excluded.display_name,
             color        = excluded.color,
             picture_url  = excluded.picture_url",
    )
    .bind(id)
    .bind(username)
    .bind(display_name)
    .bind(color)
    .bind(picture_url)
    .bind(date_created)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(())
}

pub async fn get_user_by_id(
    pool: &SqlitePool,
    id:   &str,
) -> Result<Option<User>, AppError> {
    sqlx::query_as::<_, User>(
        "SELECT id, username, display_name, color, picture_url, date_created, created_at, deleted_at
         FROM users WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

pub async fn upsert_oauth_tokens(
    pool:               &SqlitePool,
    user_id:            &str,
    access_token_enc:   &str,
    refresh_token_enc:  &str,
    access_expires_at:  i64,
    refresh_expires_at: i64,
    now:                i64,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO oauth_tokens (user_id, access_token_enc, refresh_token_enc, access_expires_at, refresh_expires_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET
             access_token_enc   = excluded.access_token_enc,
             refresh_token_enc  = excluded.refresh_token_enc,
             access_expires_at  = excluded.access_expires_at,
             refresh_expires_at = excluded.refresh_expires_at,
             updated_at         = excluded.updated_at",
    )
    .bind(user_id)
    .bind(access_token_enc)
    .bind(refresh_token_enc)
    .bind(access_expires_at)
    .bind(refresh_expires_at)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(())
}

pub async fn get_oauth_tokens(
    pool:    &SqlitePool,
    user_id: &str,
) -> Result<Option<OAuthTokens>, AppError> {
    sqlx::query_as::<_, OAuthTokens>(
        "SELECT user_id, access_token_enc, refresh_token_enc, access_expires_at, refresh_expires_at, updated_at
         FROM oauth_tokens WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

pub async fn delete_oauth_tokens(
    pool:    &SqlitePool,
    user_id: &str,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM oauth_tokens WHERE user_id = ?")
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(())
}

pub async fn delete_sessions_for_user(
    pool:    &SqlitePool,
    user_id: &str,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE user_id = ?")
        .bind(user_id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(())
}

pub async fn get_all_users(pool: &SqlitePool) -> Result<Vec<User>, AppError> {
    sqlx::query_as::<_, User>(
        "SELECT id, username, display_name, color, picture_url, date_created, created_at, deleted_at
         FROM users ORDER BY created_at ASC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

pub async fn delete_user(
    pool:    &SqlitePool,
    user_id: &str,
) -> Result<(), AppError> {
    let deleted_username = format!("deleted_{}", &user_id[..12]);
    let now              = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        "UPDATE users
         SET deleted_at   = ?,
             username     = ?,
             display_name = NULL,
             color        = NULL,
             picture_url  = NULL
         WHERE id = ?",
    )
    .bind(&now)
    .bind(&deleted_username)
    .bind(user_id)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(())
}
