// src/routes/users.rs

use std::time::Instant;
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    response::Html,
};
use tera::Context;
use crate::{
    auth::MaybeUser,
    db,
    error::AppError,
    render::render,
    AppState
};

pub async fn profile(
    State(state): State<Arc<AppState>>,
    MaybeUser(current_user): MaybeUser,
    Path(username): Path<String>,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();

    let (user, profile_title) = db::get_user_profile(&state.pool, &username)
        .await?
        .ok_or(AppError::NotFound)?;

    let mut ctx = Context::new();
    ctx.insert("current_user", &current_user);
    ctx.insert("profile_user", &user);
    ctx.insert("profile_title", &profile_title);

    let unread = match &current_user {
        Some(u) => Some(db::notifications::count_unread(&state.pool, &u.id).await?),
        None => None,
    };

    Ok(Html(render(&state.tera, "users.html", &mut ctx, start, unread)?))
}
