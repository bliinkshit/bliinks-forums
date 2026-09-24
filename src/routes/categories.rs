// src/routes/categories.rs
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
    permissions::{self, Action, ResourceType},
    render::render,
    AppState,
};

pub async fn index(
    State(state): State<Arc<AppState>>,
    MaybeUser(user): MaybeUser,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();
    let categories = db::categories::list_categories_summary(&state.pool).await?;
    let is_admin = permissions::is_admin(user.as_ref());

    let mut ctx = Context::new();
    ctx.insert("categories", &categories);
    ctx.insert("current_user", &user);
    ctx.insert("is_admin", &is_admin);

    let unread = match &user {
        Some(u) => Some(db::notifications::count_unread(&state.pool, &u.id).await?),
        None => None,
    };

    Ok(Html(render(&state.tera, "categories/index.html", &mut ctx, start, unread)?))
}

pub async fn show(
    State(state): State<Arc<AppState>>,
    MaybeUser(user): MaybeUser,
    Path(slug): Path<String>,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();

    let category = db::categories::get_category_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound)?;

    let cat_perms = db::permissions::load_resolved(
        &state.pool,
        user.as_ref().and_then(|u| u.effective_role_id()),
        ResourceType::Category,
        category.id,
    )
    .await?;
    let can_post = permissions::can(Action::Post, &cat_perms, user.as_ref());

    let user_perms = db::permissions::load_resolved(
        &state.pool,
        Some(permissions::ROLE_USER),
        ResourceType::Category,
        category.id,
    )
    .await?;
    let is_readonly = !user_perms.allows(permissions::Action::Post);

    let subcategories = db::categories::list_subcategories_summary(&state.pool, category.id).await?;
    let threads = db::list_threads(&state.pool, category.id).await?;
    let is_admin = permissions::is_admin(user.as_ref());
    let parent = match category.parent_id {
        Some(parent_id) => db::categories::get_category_by_id(&state.pool, parent_id).await?,
        None => None,
    };

    let mut ctx = Context::new();
    ctx.insert("category", &category);
    ctx.insert("subcategories", &subcategories);
    ctx.insert("threads", &threads);
    ctx.insert("current_user", &user);
    ctx.insert("can_post", &can_post);
    ctx.insert("is_readonly", &is_readonly);
    ctx.insert("is_admin", &is_admin);
    ctx.insert("parent", &parent);

    let unread = match &user {
        Some(u) => Some(db::notifications::count_unread(&state.pool, &u.id).await?),
        None => None,
    };

    Ok(Html(render(&state.tera, "categories/show.html", &mut ctx, start, unread)?))
}

pub async fn new_thread_form(
    State(state): State<Arc<AppState>>,
    MaybeUser(user): MaybeUser,
    Path(slug): Path<String>,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();

    if user.is_none() {
        return Err(AppError::Forbidden);
    }

    let category = db::categories::get_category_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound)?;

    let cat_perms = db::permissions::load_resolved(
        &state.pool,
        user.as_ref().and_then(|u| u.effective_role_id()),
        ResourceType::Category,
        category.id,
    )
    .await?;
    permissions::require(Action::Post, &cat_perms, user.as_ref())?;

    let mut ctx = Context::new();
    ctx.insert("category", &category);
    ctx.insert("current_user", &user);

    let unread = match &user {
        Some(u) => Some(db::notifications::count_unread(&state.pool, &u.id).await?),
        None => None,
    };

    Ok(Html(render(&state.tera, "categories/new_thread.html", &mut ctx, start, unread)?))
}
