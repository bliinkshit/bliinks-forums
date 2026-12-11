// src/db/categories.rs

use sqlx::SqlitePool;

use crate::models::{
    category::{Category, CategorySummary, SubcategorySummary},
};


pub async fn list_categories(pool: &SqlitePool) -> sqlx::Result<Vec<Category>> {
    sqlx::query_as(
        "SELECT id, slug, name, description, position, created_at, parent_id
         FROM categories
         WHERE deleted_at IS NULL
         ORDER BY position ASC, id ASC"
    )
    .fetch_all(pool)
    .await
}

pub async fn list_categories_summary(pool: &SqlitePool) -> sqlx::Result<Vec<CategorySummary>> {
    sqlx::query_as(
        "SELECT
            c.id,
            c.slug,
            c.name,
            c.description,
            c.position,
            c.created_at,
            c.parent_id,
            t.title        AS last_thread_title,
            t.id           AS last_thread_id,
            (SELECT COUNT(*) FROM posts 
                WHERE category_id = c.id
                OR category_id IN (
                    SELECT id FROM categories WHERE parent_id = c.id
                )
            ) AS thread_count,
            lu.username    AS last_post_username,
            lu.display_name AS last_post_display_name,
            lu.color    AS last_post_color,
            COALESCE(r.created_at, t.created_at) AS last_post_at
        FROM categories c
        LEFT JOIN (
            SELECT p.*
            FROM posts p
            WHERE p.parent_id IS NULL AND p.deleted_at IS NULL
        ) t ON t.id = (
            SELECT p2.id FROM posts p2
            WHERE p2.category_id = c.id AND p2.parent_id IS NULL AND p2.deleted_at IS NULL
            ORDER BY (
                SELECT COALESCE(MAX(r2.created_at), p2.created_at)
                FROM posts r2
                WHERE r2.parent_id = p2.id
            ) DESC
            LIMIT 1
        )
        LEFT JOIN (
            SELECT parent_id, MAX(created_at) AS created_at, author_id
            FROM posts
            WHERE parent_id IS NOT NULL
            GROUP BY parent_id
        ) latest_reply ON latest_reply.parent_id = t.id
        LEFT JOIN posts r ON r.parent_id = t.id AND r.created_at = latest_reply.created_at
        LEFT JOIN users lu ON lu.id = COALESCE(r.author_id, t.author_id)
        WHERE c.parent_id IS NULL AND c.deleted_at IS NULL
        ORDER BY c.position ASC, c.id ASC"
    )
    .fetch_all(pool)
    .await
}

pub async fn list_subcategories_summary(
    pool: &SqlitePool,
    parent_id: i64,
) -> sqlx::Result<Vec<SubcategorySummary>> {
    sqlx::query_as(
        "SELECT
            c.id,
            c.slug,
            c.name,
            c.description,
            c.position,
            t.title        AS last_thread_title,
            t.id           AS last_thread_id,
            (SELECT COUNT(*) FROM posts WHERE category_id = c.id) AS thread_count,
            lu.username    AS last_post_username,
            lu.display_name AS last_post_display_name,
            lu.color    AS last_post_color,
            COALESCE(r.created_at, t.created_at) AS last_post_at
        FROM categories c
        LEFT JOIN (
            SELECT p.*
            FROM posts p
            WHERE p.parent_id IS NULL AND p.deleted_at IS NULL
        ) t ON t.id = (
            SELECT p2.id FROM posts p2
            WHERE p2.category_id = c.id AND p2.parent_id IS NULL AND p2.deleted_at IS NULL
            ORDER BY (
                SELECT COALESCE(MAX(r2.created_at), p2.created_at)
                FROM posts r2
                WHERE r2.parent_id = p2.id
            ) DESC
            LIMIT 1
        )
        LEFT JOIN (
            SELECT parent_id, MAX(created_at) AS created_at, author_id
            FROM posts
            WHERE parent_id IS NOT NULL
            GROUP BY parent_id
        ) latest_reply ON latest_reply.parent_id = t.id
        LEFT JOIN posts r ON r.parent_id = t.id AND r.created_at = latest_reply.created_at
        LEFT JOIN users lu ON lu.id = COALESCE(r.author_id, t.author_id)
        WHERE c.parent_id = ? AND c.deleted_at IS NULL
        ORDER BY c.position ASC, c.id ASC"
    )
    .bind(parent_id)
    .fetch_all(pool)
    .await
}

pub async fn get_category_by_id(pool: &SqlitePool, id: i64) -> sqlx::Result<Option<Category>> {
    sqlx::query_as(
        "SELECT id, slug, name, description, position, created_at, parent_id
         FROM categories WHERE id = ? AND deleted_at IS NULL"
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn get_category_by_slug(pool: &SqlitePool, slug: &str) -> sqlx::Result<Option<Category>> {
    sqlx::query_as(
        "SELECT id, slug, name, description, position, created_at, parent_id
         FROM categories WHERE slug = ? AND deleted_at IS NULL"
    )
    .bind(slug)
    .fetch_optional(pool)
    .await
}

pub async fn create_category(
    pool: &SqlitePool,
    slug: &str,
    name: &str,
    description: &str,
    position: i64,
    parent_id: Option<i64>,
) -> sqlx::Result<Category> {
    sqlx::query_as(
        "INSERT INTO categories (slug, name, description, position, parent_id)
         VALUES (?, ?, ?, ?, ?)
         RETURNING id, slug, name, description, position, created_at, parent_id"
    )
    .bind(slug)
    .bind(name)
    .bind(description)
    .bind(position)
    .bind(parent_id)
    .fetch_one(pool)
    .await
}

pub async fn delete_category(pool: &SqlitePool, id: i64, actor_id: &str) -> sqlx::Result<bool> {
    let mut tx = pool.begin().await?;

    let rows = sqlx::query(
        "UPDATE categories SET deleted_at = datetime('now')
         WHERE id = ? AND deleted_at IS NULL"
    )
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    if rows == 0 {
        tx.rollback().await?;
        return Ok(false);
    }

    sqlx::query(
        "INSERT INTO audit_log (actor_id, action, target) VALUES (?, ?, ?)"
    )
    .bind(actor_id)
    .bind("category.delete")
    .bind(id.to_string())
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}

pub async fn update_category(
    pool: &SqlitePool,
    id: i64,
    slug: &str,
    name: &str,
    description: &str,
    position: i64,
    parent_id: Option<i64>,
) -> sqlx::Result<bool> {
    let rows = sqlx::query(
        "UPDATE categories SET slug = ?, name = ?, description = ?, position = ?, parent_id = ?
         WHERE id = ? AND deleted_at IS NULL"
    )
    .bind(slug)
    .bind(name)
    .bind(description)
    .bind(position)
    .bind(parent_id)
    .bind(id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows > 0)
}
