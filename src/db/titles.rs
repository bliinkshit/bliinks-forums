// src/db/titles.rs

use std::collections::HashMap;

use sqlx::SqlitePool;

use crate::models::title::{ResolvedTitle, Title};

pub async fn get_title_by_id(pool: &SqlitePool, id: i64) -> sqlx::Result<Option<Title>> {
    sqlx::query_as("SELECT id, name, kind, min_posts, role_id, priority FROM titles WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn list_titles(pool: &SqlitePool) -> sqlx::Result<Vec<Title>> {
    sqlx::query_as(
        "SELECT id, name, kind, min_posts, role_id, priority FROM titles ORDER BY priority ASC",
    )
    .fetch_all(pool)
    .await
}

pub async fn list_titles_for_role(pool: &SqlitePool, role_id: i64) -> sqlx::Result<Vec<Title>> {
    sqlx::query_as(
        "SELECT id, name, kind, min_posts, role_id, priority FROM titles
         WHERE kind = 'role' AND role_id = ?
         ORDER BY priority DESC",
    )
    .bind(role_id)
    .fetch_all(pool)
    .await
}

pub async fn set_user_title(
    pool: &SqlitePool,
    user_id: &str,
    title_id: Option<i64>,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET title_id = ? WHERE id = ?")
        .bind(title_id)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list_selectable_titles(
    pool: &SqlitePool,
    role_id: Option<i64>,
    post_count: i64,
) -> sqlx::Result<Vec<Title>> {
    let role_id = role_id.unwrap_or(1);
    sqlx::query_as(
        "SELECT id, name, kind, min_posts, role_id, priority FROM titles
         WHERE (kind = 'post_count' AND min_posts <= ?)
            OR (kind = 'role'       AND role_id   = ?)
         ORDER BY kind DESC, priority ASC",
    )
    .bind(post_count)
    .bind(role_id)
    .fetch_all(pool)
    .await
}

/// Single-user resolution, used on profile pages and settings.
pub async fn resolve_title(
    pool: &SqlitePool,
    selected_title_id: Option<i64>,
    role_id: Option<i64>,
    post_count: i64,
) -> sqlx::Result<Option<ResolvedTitle>> {
    if let Some(id) = selected_title_id {
        let title: Option<Title> = get_title_by_id(pool, id).await?;
        return Ok(title.map(ResolvedTitle::from));
    }

    let role_id = role_id.unwrap_or(1);

    let role_title: Option<Title> = sqlx::query_as(
        "SELECT id, name, kind, min_posts, role_id, priority FROM titles
         WHERE kind = 'role' AND role_id = ?
         ORDER BY priority DESC
         LIMIT 1",
    )
    .bind(role_id)
    .fetch_optional(pool)
    .await?;

    if let Some(t) = role_title {
        return Ok(Some(ResolvedTitle::from(t)));
    }

    let post_title: Option<Title> = sqlx::query_as(
        "SELECT id, name, kind, min_posts, role_id, priority FROM titles
         WHERE kind = 'post_count' AND min_posts <= ?
         ORDER BY min_posts DESC
         LIMIT 1",
    )
    .bind(post_count)
    .fetch_optional(pool)
    .await?;

    Ok(post_title.map(ResolvedTitle::from))
}

/// Batch resolution for a page of posts. Two queries total regardless of page size:
///   1. Fetch all explicitly selected titles by ID (deduplicated).
///   2. Fetch all role + post_count titles once for fallback resolution.
pub async fn resolve_titles_batch(
    pool: &SqlitePool,
    authors: &[(Option<i64>, Option<i64>, i64)], // (title_id, role_id, post_count)
) -> sqlx::Result<Vec<Option<ResolvedTitle>>> {
    let explicit_ids: Vec<i64> = authors
        .iter()
        .filter_map(|(tid, _, _)| *tid)
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();

    let explicit_map: HashMap<i64, Title> = if explicit_ids.is_empty() {
        HashMap::new()
    } else {
        let placeholders = explicit_ids.iter().map(|_| "?").collect::<Vec<_>>().join(", ");
        let query = format!(
            "SELECT id, name, kind, min_posts, role_id, priority FROM titles WHERE id IN ({})",
            placeholders
        );
        let mut q = sqlx::query_as::<_, Title>(&query);
        for id in &explicit_ids {
            q = q.bind(id);
        }
        q.fetch_all(pool)
            .await?
            .into_iter()
            .map(|t| (t.id, t))
            .collect()
    };

    let all_fallback: Vec<Title> = sqlx::query_as(
        "SELECT id, name, kind, min_posts, role_id, priority FROM titles
         WHERE kind IN ('role', 'post_count')
         ORDER BY priority DESC",
    )
    .fetch_all(pool)
    .await?;

    // role_map: best (highest priority) role title per role_id.
    // post_count_titles: ordered highest priority first, so the first match wins.
    let mut role_map: HashMap<i64, &Title> = HashMap::new();
    let mut post_count_titles: Vec<&Title> = Vec::new();

    for t in &all_fallback {
        match t.kind.as_str() {
            "role" => {
                if let Some(rid) = t.role_id {
                    role_map.entry(rid).or_insert(t);
                }
            }
            "post_count" => post_count_titles.push(t),
            _ => {}
        }
    }

    let mut results = Vec::with_capacity(authors.len());

    for (title_id, role_id, post_count) in authors {
        let resolved = if let Some(id) = title_id {
            explicit_map.get(id).cloned().map(ResolvedTitle::from)
        } else {
            let rid = role_id.unwrap_or(1);
            if let Some(t) = role_map.get(&rid) {
                Some(ResolvedTitle::from((*t).clone()))
            } else {
                post_count_titles
                    .iter()
                    .find(|t| t.min_posts.map_or(false, |mp| mp <= *post_count))
                    .map(|t| ResolvedTitle::from((*t).clone()))
            }
        };
        results.push(resolved);
    }

    Ok(results)
}
