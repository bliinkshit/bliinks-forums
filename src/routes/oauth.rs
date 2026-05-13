// src/routes/oauth.rs
use std::sync::Arc;

use axum::{
    extract::{Query, State},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    db::queries::{
        delete_oauth_tokens, delete_sessions_for_user, get_oauth_tokens, upsert_oauth_tokens,
        upsert_user,
    },
    error::{AppError, AppErrorResponse},
    oauth::{
        authorize_url, decrypt_token, encrypt_token, exchange_code, fetch_userinfo, refresh_tokens,
        revoke_token,
    },
    session::{clear_cookies, Session},
    AppState,
};

pub const USER_SESSION_KEY: &str = "user_id";
const OAUTH_STATE_KEY: &str = "oauth_state";
const REFRESH_MARGIN_SECS: i64 = 60;

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

pub async fn handle_login(
    mut session:  Session,
    State(state): State<Arc<AppState>>,
) -> Result<Response, AppErrorResponse> {
    let oauth_state = Uuid::new_v4().to_string();
    session.insert(OAUTH_STATE_KEY, &oauth_state);
    session.save().await;

    let secure = !crate::cfg::CONFIG.general.dev;
    let url    = authorize_url(&oauth_state);

    Ok((
        axum::http::HeaderMap::from_iter([(
            axum::http::header::SET_COOKIE,
            session.cookie_header(secure),
        )]),
        Redirect::to(&url),
    )
        .into_response())
}

#[derive(Debug, Deserialize)]
pub struct CallbackParams {
    pub code:  Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

pub async fn handle_callback(
    mut session:   Session,
    State(state):  State<Arc<AppState>>,
    Query(params): Query<CallbackParams>,
) -> Result<Response, AppErrorResponse> {
    let err = |e: AppError| AppErrorResponse(Arc::clone(&state), e);

    if params.error.is_some() {
        return Err(err(AppError::OAuth("access denied by user".into())));
    }

    let code        = params.code.as_deref().unwrap_or("");
    let given_state = params.state.as_deref().unwrap_or("");
    let stored_state: Option<String> = session.get(OAUTH_STATE_KEY);

    if stored_state.as_deref() != Some(given_state) || given_state.is_empty() {
        return Err(err(AppError::OAuth("state mismatch".into())));
    }

    session.remove(OAUTH_STATE_KEY);

    let tokens   = exchange_code(&state.http, code).await.map_err(|e| err(e))?;
    let userinfo = fetch_userinfo(&state.http, &tokens.access_token).await.map_err(|e| err(e))?;

    let now     = now_unix();
    let now_rfc = chrono::Utc::now().to_rfc3339();

    upsert_user(
        &state.pool,
        &userinfo.sub,
        &userinfo.username,
        userinfo.display_name.as_deref(),
        userinfo.color.as_deref(),
        userinfo.picture.as_deref(),
        &userinfo.date_created,
        &now_rfc,
    )
    .await
    .map_err(|e| err(e))?;

    let access_enc  = encrypt_token(&tokens.access_token).map_err(|e| err(e))?;
    let refresh_enc = encrypt_token(&tokens.refresh_token).map_err(|e| err(e))?;

    upsert_oauth_tokens(
        &state.pool,
        &userinfo.sub,
        &access_enc,
        &refresh_enc,
        now + tokens.expires_in,
        now + 30 * 24 * 3600,
        now,
    )
    .await
    .map_err(|e| err(e))?;

    session.user_id = Some(userinfo.sub.clone());
    session.insert(USER_SESSION_KEY, &userinfo.sub);
    session.regenerate().await;

    let secure = !crate::cfg::CONFIG.general.dev;

    Ok((
        axum::http::HeaderMap::from_iter([(
            axum::http::header::SET_COOKIE,
            session.cookie_header(secure),
        )]),
        Redirect::to("/"),
    )
        .into_response())
}

pub async fn handle_logout(
    session:      Session,
    State(state): State<Arc<AppState>>,
) -> Response {
    let secure = !crate::cfg::CONFIG.general.dev;

    if let Some(user_id) = session.get::<String>(USER_SESSION_KEY) {
        if let Ok(Some(row)) = get_oauth_tokens(&state.pool, &user_id).await {
            if let Ok(refresh_token) = decrypt_token(&row.refresh_token_enc) {
                let _ = revoke_token(&state.http, &refresh_token).await;
            }
        }
        let _ = delete_oauth_tokens(&state.pool, &user_id).await;
        let _ = delete_sessions_for_user(&state.pool, &user_id).await;
    }

    session.destroy().await;
    (clear_cookies(secure), Redirect::to("/auth/login")).into_response()
}

pub async fn get_valid_access_token(
    state:   &Arc<AppState>,
    user_id: &str,
) -> Result<String, AppError> {
    let row = get_oauth_tokens(&state.pool, user_id)
        .await?
        .ok_or(AppError::Unauthenticated)?;

    let now = now_unix();

    if row.access_expires_at - now > REFRESH_MARGIN_SECS {
        return decrypt_token(&row.access_token_enc);
    }

    if row.refresh_expires_at <= now {
        return Err(AppError::Unauthenticated);
    }

    let refresh_token = decrypt_token(&row.refresh_token_enc)?;
    let new_tokens    = refresh_tokens(&state.http, &refresh_token).await?;

    let access_enc  = encrypt_token(&new_tokens.access_token)?;
    let refresh_enc = encrypt_token(&new_tokens.refresh_token)?;

    upsert_oauth_tokens(
        &state.pool,
        user_id,
        &access_enc,
        &refresh_enc,
        now + new_tokens.expires_in,
        now + 30 * 24 * 3600,
        now,
    )
    .await?;

    Ok(new_tokens.access_token)
}
