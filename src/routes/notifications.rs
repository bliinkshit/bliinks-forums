// src/routes/notifications.rs
use std::time::Instant;
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    response::{Html, Redirect},
};
use tera::Context;

use crate::{
    auth::RequireUser,
    db,
    error::AppError,
    render::render,
    AppState,
};

pub async fn index(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();

    let buckets = db::notifications::list_for_user(&state.pool, &user.id).await?;
    let unread_count = buckets.iter().filter(|b| b.read_at.is_none()).count() as i64;

    db::notifications::mark_all_read(&state.pool, &user.id).await?;

    let mut ctx = Context::new();
    ctx.insert("current_user", &user);
    ctx.insert("notifications", &buckets);

    Ok(Html(render(
        &state.tera,
        "notifications.html",
        &mut ctx,
        start,
        Some(unread_count),
    )?))
}

pub async fn mark_read(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
    Path(bucket_id): Path<i64>,
) -> Result<Redirect, AppError> {
    db::notifications::mark_one_read(&state.pool, bucket_id, &user.id).await?;
    Ok(Redirect::to("/notifications"))
}
