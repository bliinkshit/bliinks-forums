// src/helpers.rs
use sqlx::SqlitePool;
use tera::Context;

use crate::{
    db::{models::User, queries::get_user_by_id},
    routes::oauth::USER_SESSION_KEY,
    session::Session,
};

pub async fn get_user_ctx(pool: &SqlitePool, session: &Session, ctx: &mut Context) {
    let Some(user_id) = session.get::<String>(USER_SESSION_KEY) else { return };
    let Ok(Some(user)) = get_user_by_id(pool, &user_id).await else { return };
    ctx.insert("auth_username",     &user.username);
    ctx.insert("auth_display_name", &user.display_name);
    ctx.insert("auth_color",        &user.color);
    ctx.insert("auth_picture_url",  &user.picture_url);
}

pub fn insert_user_ctx(ctx: &mut Context, user: &User) {
    ctx.insert("auth_username",     &user.username);
    ctx.insert("auth_display_name", &user.display_name);
    ctx.insert("auth_color",        &user.color);
    ctx.insert("auth_picture_url",  &user.picture_url);
}

#[macro_export]
macro_rules! render_err {
    ($state:expr, $template:expr, $ctx:expr, $msg:expr, $start:expr) => {{
        $ctx.insert("error", $msg);
        let html = $crate::render::render(&$state.tera, $template, &mut $ctx, $start)
            .map_err(|e| $crate::error::AppErrorResponse(Arc::clone(&$state), e))?;
        return Ok(axum::response::IntoResponse::into_response(axum::response::Html(html)));
    }};
}
