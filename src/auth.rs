// src/auth.rs
use std::sync::Arc;

use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{request::Parts, StatusCode},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use tower_sessions::Session;

use crate::{models::user::SessionUser, AppState};

pub const SESSION_USER_KEY: &str = "user";
pub const ACCESS_TOKEN_KEY: &str = "access_token";

pub async fn get_session_user(session: &Session) -> Option<SessionUser> {
    session.get::<SessionUser>(SESSION_USER_KEY).await.ok()?
}

pub async fn set_session_user(session: &Session, user: &SessionUser) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    session.insert(SESSION_USER_KEY, user.clone()).await?;
    Ok(())
}

pub async fn clear_session(session: &Session) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    session.flush().await?;
    Ok(())
}

pub struct MaybeUser(pub Option<SessionUser>);

#[async_trait]
impl FromRequestParts<Arc<AppState>> for MaybeUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, _state: &Arc<AppState>) -> Result<Self, Self::Rejection> {
        let session = parts
            .extensions
            .get::<Session>()
            .cloned()
            .expect("SessionLayer must be installed");
        let user = get_session_user(&session).await;
        Ok(MaybeUser(user))
    }
}

#[derive(Deserialize)]
struct IdpUserInfo {
    sub: String,
    role: String,
}

pub struct RequireAdmin(pub SessionUser);

#[async_trait]
impl FromRequestParts<Arc<AppState>> for RequireAdmin {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &Arc<AppState>) -> Result<Self, Self::Rejection> {
        let session = parts
            .extensions
            .get::<Session>()
            .cloned()
            .expect("SessionLayer must be installed");

        let user = get_session_user(&session)
            .await
            .ok_or_else(|| Redirect::to("/login").into_response())?;

        if !crate::permissions::is_admin(Some(&user)) {
            return Err(StatusCode::FORBIDDEN.into_response());
        }

        let token = session
            .get::<String>(ACCESS_TOKEN_KEY)
            .await
            .ok()
            .flatten()
            .ok_or_else(|| StatusCode::FORBIDDEN.into_response())?;

        let res = reqwest::Client::new()
            .get(&state.oauth_userinfo_url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|_| StatusCode::BAD_GATEWAY.into_response())?;

        if !res.status().is_success() {
            return Err(StatusCode::FORBIDDEN.into_response());
        }

        let info: IdpUserInfo = res
            .json()
            .await
            .map_err(|_| StatusCode::FORBIDDEN.into_response())?;

        if info.role != "admin" || info.sub != user.id {
            return Err(StatusCode::FORBIDDEN.into_response());
        }

        Ok(RequireAdmin(user))
    }
}

pub struct RequireUser(pub SessionUser);

#[async_trait]
impl FromRequestParts<Arc<AppState>> for RequireUser {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &Arc<AppState>) -> Result<Self, Self::Rejection> {
        let MaybeUser(maybe) = MaybeUser::from_request_parts(parts, state).await?;
        match maybe {
            Some(user) => Ok(RequireUser(user)),
            None => Err(Redirect::to("/login").into_response()),
        }
    }
}
