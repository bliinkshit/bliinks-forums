// src/routes/posts.rs
use std::time::{Duration, Instant};
use std::sync::Arc;

use axum::{
    extract::{Form, Path, State},
    response::{Html, Redirect},
};
use serde::Deserialize;
use tera::Context;

use crate::{
    auth::{MaybeUser, RequireUser},
    db,
    error::AppError,
    permissions::{self, Action, ResourceType},
    render::render,
    AppState,
};

const REPLIES_PER_PAGE: i64 = 10;

pub async fn show(
    State(state): State<Arc<AppState>>,
    MaybeUser(user): MaybeUser,
    Path((slug, post_id)): Path<(String, i64)>,
) -> Result<Html<String>, AppError> {
    show_inner(state, user, slug, post_id, None).await
}

pub async fn show_paged(
    State(state): State<Arc<AppState>>,
    MaybeUser(user): MaybeUser,
    Path((slug, post_id, page)): Path<(String, i64, i64)>,
) -> Result<Html<String>, AppError> {
    show_inner(state, user, slug, post_id, Some(page)).await
}

async fn show_inner(
    state: Arc<AppState>,
    user: Option<crate::models::user::SessionUser>,
    slug: String,
    post_id: i64,
    page: Option<i64>,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();

    let category = db::categories::get_category_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound)?;

    let cat_perms = db::permissions::load_resolved(
        &state.pool,
        user.as_ref().and_then(|u: &crate::models::user::SessionUser| u.effective_role_id()),
        ResourceType::Category,
        category.id,
    )
    .await?;
    permissions::require(Action::Read, &cat_perms, user.as_ref())?;

    let post = db::get_post(&state.pool, post_id)
        .await?
        .ok_or(AppError::NotFound)?;

    if post.category_id != category.id {
        return Err(AppError::NotFound);
    }

    let post_perms = db::permissions::load_resolved(
        &state.pool,
        user.as_ref().and_then(|u: &crate::models::user::SessionUser| u.effective_role_id()),
        ResourceType::Post,
        post_id,
    )
    .await?;
    permissions::require(Action::Read, &post_perms, user.as_ref())?;

    let reply_count = db::count_replies(&state.pool, post_id).await?;
    let total_pages = ((reply_count + REPLIES_PER_PAGE - 1) / REPLIES_PER_PAGE).max(1);
    let current_page = page.unwrap_or(1).clamp(1, total_pages);
    let offset = (current_page - 1) * REPLIES_PER_PAGE;

    let replies = db::list_replies_page(&state.pool, post_id, REPLIES_PER_PAGE, offset).await?;
    let is_admin = permissions::is_admin(user.as_ref());

    let can_reply = !post.is_locked
        && permissions::can(Action::Reply, &post_perms, user.as_ref());

    let can_edit_post = is_admin
        || (user.as_ref().map(|u| u.id.as_str() == post.author_id.as_str()).unwrap_or(false)
            && permissions::can(Action::Edit, &cat_perms, user.as_ref()));

    let all_categories = if is_admin {
        db::categories::list_categories(&state.pool).await?
    } else {
        vec![]
    };

    let unread = match &user {
        Some(u) => Some(db::notifications::count_unread(&state.pool, &u.id).await?),
        None => None,
    };

    let mut ctx = Context::new();
    ctx.insert("category", &category);
    ctx.insert("post", &post);
    ctx.insert("replies", &replies);
    ctx.insert("current_user", &user);
    ctx.insert("can_reply", &can_reply);
    ctx.insert("can_edit_post", &can_edit_post);
    ctx.insert("is_admin", &is_admin);
    ctx.insert("all_categories", &all_categories);
    let pages: Vec<i64> = (1..=total_pages).collect();
    ctx.insert("current_page", &current_page);
    ctx.insert("total_pages", &total_pages);
    ctx.insert("reply_count", &reply_count);
    ctx.insert("offset", &offset);
    ctx.insert("replies_per_page", &REPLIES_PER_PAGE);
    ctx.insert("pages", &pages);

    Ok(Html(render(&state.tera, "posts/show.html", &mut ctx, start, unread)?))
}

#[derive(Deserialize)]
pub struct NewThreadForm {
    pub title: String,
    pub body: String,
}

pub async fn create_thread(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
    Path(slug): Path<String>,
    Form(form): Form<NewThreadForm>,
) -> Result<Redirect, AppError> {
    let category = db::categories::get_category_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound)?;

    let perms = db::permissions::load_resolved(
        &state.pool,
        user.effective_role_id(),
        ResourceType::Category,
        category.id,
    )
    .await?;
    permissions::require(Action::Post, &perms, Some(&user))?;

    if !crate::ratelimit::allow(&format!("write:{}", user.id), 10, Duration::from_secs(60)) {
        return Err(AppError::RateLimited);
    }

    if form.title.chars().count() > 200 || form.body.len() > 50_000 {
        return Err(AppError::BadRequest("Post is too long.".into()));
    }

    let post = db::create_thread(
        &state.pool,
        category.id,
        &user.id,
        &form.title,
        &form.body,
    )
    .await?;

    Ok(Redirect::to(&format!("/categories/{}/posts/{}", slug, post.id)))
}

fn empty_string_as_none<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    match opt.as_deref() {
        Some("") | None => Ok(None),
        Some(s) => s.parse::<i64>().map(Some).map_err(serde::de::Error::custom),
    }
}

#[derive(Deserialize)]
pub struct NewReplyForm {
    pub body: String,

    #[serde(default, deserialize_with = "empty_string_as_none")]
    pub quoted_post_id: Option<i64>,
}

pub async fn create_reply(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
    Path((slug, post_id)): Path<(String, i64)>,
    Form(form): Form<NewReplyForm>,
) -> Result<Redirect, AppError> {
    let category = db::categories::get_category_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound)?;

    let cat_perms = db::permissions::load_resolved(
        &state.pool,
        user.effective_role_id(),
        ResourceType::Category,
        category.id,
    )
    .await?;
    permissions::require(Action::Post, &cat_perms, Some(&user))?;

    let parent = db::get_post(&state.pool, post_id)
        .await?
        .ok_or(AppError::NotFound)?;

    if parent.category_id != category.id {
        return Err(AppError::NotFound);
    }

    if !crate::ratelimit::allow(&format!("write:{}", user.id), 10, Duration::from_secs(60)) {
        return Err(AppError::RateLimited);
    }

    if form.body.len() > 50_000 {
        return Err(AppError::BadRequest("Reply is too long.".into()));
    }

    if parent.is_locked && !permissions::is_admin(Some(&user)) {
        return Err(AppError::Forbidden);
    }

    let post_perms = db::permissions::load_resolved(
        &state.pool,
        user.effective_role_id(),
        ResourceType::Post,
        post_id,
    )
    .await?;
    permissions::require(Action::Reply, &post_perms, Some(&user))?;

    let reply = db::create_reply(
        &state.pool,
        category.id,
        parent.id,
        &user.id,
        &form.body,
        form.quoted_post_id,
    )
    .await?;

    dispatch_reply_notifications(&state, &parent, &user.id, reply.id, form.quoted_post_id).await;

    Ok(Redirect::to(&format!("/categories/{}/posts/{}", slug, post_id)))
}

async fn dispatch_reply_notifications(
    state: &Arc<AppState>,
    parent: &crate::models::post::PostWithAuthor,
    actor_id: &str,
    reply_id: i64,
    quoted_post_id: Option<i64>,
) {
    if let Some(qid) = quoted_post_id {
        if let Ok(Some(quoted)) = db::get_post(&state.pool, qid).await {
            let _ = db::notifications::notify_quote_mention(
                &state.pool,
                parent.id,
                &quoted.author_id,
                actor_id,
                reply_id,
            )
            .await;

            // If the quoted author is also the thread author, the quote_mention
            // bucket already covers them — skip the thread_reply to avoid the
            // duplicate. Otherwise notify the thread author separately.
            if quoted.author_id != parent.author_id {
                let _ = db::notifications::notify_thread_reply(
                    &state.pool,
                    parent.id,
                    &parent.author_id,
                    actor_id,
                    reply_id,
                )
                .await;
            }

            return;
        }
    }

    let _ = db::notifications::notify_thread_reply(
        &state.pool,
        parent.id,
        &parent.author_id,
        actor_id,
        reply_id,
    )
    .await;
}

#[derive(Deserialize)]
pub struct EditPostForm {
    pub title: Option<String>,
    pub body: String,
    pub category_id: Option<i64>,
}

pub async fn edit_post(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
    Path((slug, post_id)): Path<(String, i64)>,
    Form(form): Form<EditPostForm>,
) -> Result<Redirect, AppError> {
    let category = db::categories::get_category_by_slug(&state.pool, &slug)
        .await?
        .ok_or(AppError::NotFound)?;

    let post = db::get_post(&state.pool, post_id)
        .await?
        .ok_or(AppError::NotFound)?;

    if post.deleted_at.is_some() {
        return Err(AppError::Forbidden);
    }

    if post.category_id != category.id {
        return Err(AppError::NotFound);
    }

    if !crate::ratelimit::allow(&format!("write:{}", user.id), 10, Duration::from_secs(60)) {
        return Err(AppError::RateLimited);
    }

    if form.body.len() > 50_000 {
        return Err(AppError::BadRequest("Post is too long.".into()));
    }

    let is_admin = permissions::is_admin(Some(&user));

    if !is_admin {
        let cat_perms = db::permissions::load_resolved(
            &state.pool,
            user.effective_role_id(),
            ResourceType::Category,
            category.id,
        )
        .await?;
        permissions::require(Action::Edit, &cat_perms, Some(&user))?;

        if post.author_id != user.id {
            return Err(AppError::Forbidden);
        }
    }

    if let Some(title) = form.title.as_deref() {
        if title.chars().count() > 200 {
            return Err(AppError::BadRequest("Title is too long.".into()));
        }
    }

    let new_title = form.title.as_deref().filter(|t| !t.is_empty());

    db::update_post(&state.pool, post_id, new_title.as_deref(), &form.body, &user.id).await?;

    if is_admin {
        if let Some(new_cat_id) = form.category_id {
            if new_cat_id != category.id {
                db::categories::get_category_by_id(&state.pool, new_cat_id)
                    .await?
                    .ok_or(AppError::NotFound)?;

                db::move_thread(&state.pool, post_id, new_cat_id).await?;

                let new_cat = db::categories::get_category_by_id(&state.pool, new_cat_id)
                    .await?
                    .ok_or(AppError::NotFound)?;
                return Ok(Redirect::to(&format!(
                    "/categories/{}/posts/{}",
                    new_cat.slug, post_id
                )));
            }
        }
    }

    Ok(Redirect::to(&format!("/categories/{}/posts/{}", slug, post_id)))
}
