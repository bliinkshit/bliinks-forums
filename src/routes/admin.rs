use std::time::Instant;
use std::sync::Arc;

use axum::{
    extract::{Form, Path, State},
    response::{Html, Redirect},
};
use serde::Deserialize;
use tera::Context;

use crate::{
    auth::RequireAdmin,
    db,
    error::AppError,
    permissions::{self, ResourceType},
    render::render,
    AppState,
};

pub async fn new_category_form(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();
    permissions::require_admin(&user)?;

    let categories = db::categories::list_categories_summary(&state.pool).await?;

    let mut ctx = Context::new();
    ctx.insert("current_user", &user);
    ctx.insert("categories", &categories);
    ctx.insert("is_admin", &true);

    let buckets = db::notifications::list_for_user(&state.pool, &user.id).await?;
    let unread_count = buckets.iter().filter(|b| b.read_at.is_none()).count() as i64;

    Ok(Html(render(&state.tera, "categories/new_category.html", &mut ctx, start, Some(unread_count))?))
}

pub async fn new_subcategory_form(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();
    permissions::require_admin(&user)?;

    let category = db::categories::get_category_by_id(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let categories = db::categories::list_categories_summary(&state.pool).await?;

    let parent = match category.parent_id {
        Some(parent_id) => db::categories::get_category_by_id(&state.pool, parent_id).await?,
        None => None,
    };

    let mut ctx = Context::new();
    ctx.insert("current_user", &user);
    ctx.insert("categories", &categories);
    ctx.insert("is_admin", &true);
    ctx.insert("category", &category);
    ctx.insert("parent", &parent);

    let buckets = db::notifications::list_for_user(&state.pool, &user.id).await?;
    let unread_count = buckets.iter().filter(|b| b.read_at.is_none()).count() as i64;

    Ok(Html(render(&state.tera, "categories/new_category.html", &mut ctx, start, Some(unread_count))?))
}

fn empty_string_as_none<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    Ok(match opt.as_deref() {
        Some("") | None => None,
        Some(s) => s.parse().map(Some).map_err(serde::de::Error::custom)?,
    })
}

#[derive(Deserialize)]
pub struct NewCategoryForm {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub position: i64,
    #[serde(deserialize_with = "empty_string_as_none")]
    pub parent_id: Option<i64>,
}

pub async fn create_category(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Form(form): Form<NewCategoryForm>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    db::categories::create_category(
        &state.pool,
        &form.slug,
        &form.name,
        &form.description,
        form.position,
        form.parent_id,
    )
    .await?;

    Ok(Redirect::to("/"))
}

pub async fn edit_category_form(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(id): Path<i64>,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();
    permissions::require_admin(&user)?;

    let category = db::categories::get_category_by_id(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let categories = db::categories::list_categories_summary(&state.pool).await?;

    let mut ctx = Context::new();
    ctx.insert("current_user", &user);
    ctx.insert("category", &category);
    ctx.insert("categories", &categories);
    ctx.insert("is_admin", &true);

    let buckets = db::notifications::list_for_user(&state.pool, &user.id).await?;
    let unread_count = buckets.iter().filter(|b| b.read_at.is_none()).count() as i64;

    Ok(Html(render(&state.tera, "categories/edit_category.html", &mut ctx, start, Some(unread_count))?))
}

pub async fn update_category(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(id): Path<i64>,
    Form(form): Form<NewCategoryForm>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    let found = db::categories::update_category(
        &state.pool,
        id,
        &form.slug,
        &form.name,
        &form.description,
        form.position,
        form.parent_id,
    )
    .await?;

    if !found {
        return Err(AppError::NotFound);
    }

    Ok(Redirect::to("/"))
}

pub async fn delete_category(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(id): Path<i64>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    let found = db::categories::delete_category(&state.pool, id, &user.id).await?;
    if !found {
        return Err(AppError::NotFound);
    }

    Ok(Redirect::to("/"))
}

pub async fn toggle_category_readonly(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(id): Path<i64>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    let category = db::categories::get_category_by_id(&state.pool, id)
        .await?
        .ok_or(AppError::NotFound)?;

    let perms = db::permissions::load_resolved(
        &state.pool,
        Some(permissions::ROLE_USER),
        ResourceType::Category,
        id,
    )
    .await?;

    let currently_can_post = perms.allows(permissions::Action::Post);
    db::permissions::set_category_readonly(&state.pool, id, currently_can_post).await?;

    Ok(Redirect::to(&format!("/categories/{}", category.slug)))
}

pub async fn toggle_post_lock(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(post_id): Path<i64>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    let post = db::get_post(&state.pool, post_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let category = db::categories::get_category_by_id(&state.pool, post.category_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let perms = db::permissions::load_resolved(
        &state.pool,
        Some(permissions::ROLE_USER),
        ResourceType::Post,
        post_id,
    )
    .await?;

    let currently_can_reply = perms.allows(permissions::Action::Reply);
    if currently_can_reply {
        db::permissions::lock_post(&state.pool, post_id).await?;
    } else {
        db::permissions::unlock_post(&state.pool, post_id).await?;
    }

    Ok(Redirect::to(&format!(
        "/categories/{}/posts/{}",
        category.slug, post_id
    )))
}

pub async fn delete_post(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(post_id): Path<i64>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    let post = db::get_post(&state.pool, post_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let found = db::soft_delete_post(&state.pool, post_id).await?;
    if !found {
        return Err(AppError::NotFound);
    }

    let category = db::categories::get_category_by_id(&state.pool, post.category_id)
        .await?
        .ok_or(AppError::NotFound)?;

    let redirect = match post.parent_id {
        Some(parent_id) => format!("/categories/{}/posts/{}", category.slug, parent_id),
        None => format!("/categories/{}", category.slug),
    };

    Ok(Redirect::to(&redirect))
}

pub async fn toggle_post_pin(
    State(state): State<Arc<AppState>>,
    RequireAdmin(user): RequireAdmin,
    Path(post_id): Path<i64>,
) -> Result<Redirect, AppError> {
    permissions::require_admin(&user)?;

    let post = db::get_post(&state.pool, post_id)
        .await?
        .ok_or(AppError::NotFound)?;

    if post.parent_id.is_some() {
        return Err(AppError::Forbidden);
    }

    let category = db::categories::get_category_by_id(&state.pool, post.category_id)
        .await?
        .ok_or(AppError::NotFound)?;

    db::set_post_pinned(&state.pool, post_id, !post.is_pinned).await?;

    Ok(Redirect::to(&format!(
        "/categories/{}/posts/{}",
        category.slug, post_id
    )))
}
