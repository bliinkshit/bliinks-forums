// src/routes/auth_routes.rs
use std::sync::Arc;

use axum::{
    extract::{Query, State},
    response::{Html, Redirect},
};
use serde::Deserialize;
use tower_sessions::Session;

use crate::{
    auth::{clear_session, set_session_user},
    db,
    error::AppError,
    models::user::SessionUser,
    AppState,
};

const OAUTH_STATE_KEY: &str = "oauth_state";

pub async fn login_page(
    State(state): State<Arc<AppState>>,
    session: Session,
) -> Result<Html<String>, AppError> {
    let csrf_state = uuid::Uuid::new_v4().to_string();
    session
        .insert(OAUTH_STATE_KEY, &csrf_state)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let url = format!(
        "{}?client_id={}&redirect_uri={}&response_type=code&scope=openid%20profile&state={}",
        state.oauth_authorize_url,
        urlencoding::encode(&state.oauth_client_id),
        urlencoding::encode(&state.oauth_redirect_uri),
        urlencoding::encode(&csrf_state),
    );
    Ok(Html(format!(
        r#"<!doctype html><html><head><meta http-equiv="refresh" content="0;url={url}"></head>
<body>Redirecting to login…</body></html>"#
    )))
}

#[derive(Debug, Deserialize)]
pub struct OAuthCallbackParams {
    pub code: Option<String>,
    pub error: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Debug, Deserialize)]
struct OAuthUser {
    sub: String,
    username: String,
    display_name: Option<String>,
    color: Option<String>,
    picture: Option<String>,
    role: String,
}

pub async fn oauth_callback(
    Query(params): Query<OAuthCallbackParams>,
    State(state): State<Arc<AppState>>,
    session: Session,
) -> Result<Redirect, AppError> {
    if let Some(err) = params.error {
        tracing::warn!("OAuth provider returned error: {}", err);
        return Ok(Redirect::to("/login"));
    }

    let expected_state: Option<String> = session
        .get(OAUTH_STATE_KEY)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let _ = session.remove::<String>(OAUTH_STATE_KEY).await;

    match (params.state.as_deref(), expected_state.as_deref()) {
        (Some(got), Some(want)) if got == want => {}
        _ => {
            tracing::warn!("OAuth state mismatch or missing");
            return Ok(Redirect::to("/login"));
        }
    }

    let code = match params.code {
        Some(c) if !c.is_empty() => c,
        _ => {
            tracing::warn!("OAuth callback received no code");
            return Ok(Redirect::to("/login"));
        }
    };

    let http = reqwest::Client::new();

    let token_res = http
        .post(&state.oauth_token_url)
        .form(&[
            ("code",          code.as_str()),
            ("client_id",     state.oauth_client_id.as_str()),
            ("client_secret", state.oauth_client_secret.as_str()),
            ("redirect_uri",  state.oauth_redirect_uri.as_str()),
            ("grant_type",    "authorization_code"),
        ])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("token request failed: {e}")))?;

    if !token_res.status().is_success() {
        let status = token_res.status();
        let body = token_res.text().await.unwrap_or_default();
        tracing::warn!("Token endpoint returned {}: {}", status, body);
        return Ok(Redirect::to("/login"));
    }

    let token_data: TokenResponse = token_res
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("failed to parse token response: {e}")))?;

    let userinfo_res = http
        .get(&state.oauth_userinfo_url)
        .bearer_auth(&token_data.access_token)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("/userinfo request failed: {e}")))?;

    if !userinfo_res.status().is_success() {
        let status = userinfo_res.status();
        let body = userinfo_res.text().await.unwrap_or_default();
        tracing::warn!("/userinfo endpoint returned {}: {}", status, body);
        return Ok(Redirect::to("/login"));
    }

    let oauth_user: OAuthUser = userinfo_res
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("failed to parse /userinfo response: {e}")))?;

    let now = chrono::Utc::now().to_rfc3339();

    let user = db::upsert_user(
        &state.pool,
        &oauth_user.sub,
        &oauth_user.username,
        oauth_user.display_name.as_deref(),
        oauth_user.picture.as_deref(),
        oauth_user.role == "admin",
        oauth_user.color.as_deref(),
        &now,
    )
    .await?;

    let session_user = SessionUser::from(user);

    set_session_user(&session, &session_user)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    tracing::info!("User '{}' logged in via OAuth", session_user.username);
    Ok(Redirect::to("/"))
}

const DEV_USER_ID:       &str = "00000000-0000-0000-0000-000000000DEV";
const DEV_USER_USERNAME: &str = "dev_user";
const DEV_USER_COLOR:    &str = "#ff6600";

pub async fn dev_login(
    State(state): State<Arc<AppState>>,
    session: Session,
) -> Result<Redirect, AppError> {
    let user = db::upsert_user(
        &state.pool,
        DEV_USER_ID,
        DEV_USER_USERNAME,
        Some("Dev User"),
        None,
        true,
        Some(DEV_USER_COLOR),
        "2024-01-01T00:00:00",
    )
    .await?;

    let session_user = SessionUser::from(user);

    set_session_user(&session, &session_user)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    tracing::info!("Dev login as '{}'", DEV_USER_USERNAME);
    Ok(Redirect::to("/"))
}

pub async fn logout(session: Session) -> Result<Redirect, AppError> {
    clear_session(&session)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Redirect::to("/"))
}
