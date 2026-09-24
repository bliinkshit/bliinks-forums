// src/db/mod.rs

pub mod permissions;
pub mod notifications;
pub mod titles;
pub mod categories;

use sqlx::SqlitePool;

use crate::models::{
    post::{Post, PostSummary, PostWithAuthor},
    user::User,
    title::ResolvedTitle,
};

#[derive(sqlx::FromRow)]
struct PostWithAuthorRow {
    pub id: i64,
    pub category_id: i64,
    pub parent_id: Option<i64>,
    pub author_id: String,
    pub author_username: String,
    pub author_display_name: Option<String>,
    pub author_picture: Option<String>,
    pub author_role: i64,
    pub title: Option<String>,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub is_locked: bool,
    pub is_pinned: bool,
    pub author_color: Option<String>,
    pub author_signature: Option<String>,
    pub author_avatar_path: Option<String>,
    pub author_joined: Option<String>,
    pub author_total: i64,
    pub author_title_id: Option<i64>,
    pub author_role_id: Option<i64>,
    pub edited_by_username: Option<String>,
    pub quoted_post_id: Option<i64>,
    pub quoted_author_username: Option<String>,
    pub quoted_body: Option<String>,
    pub quoted_deleted_at: Option<String>,
}

async fn resolve_post_author_titles(
    pool: &SqlitePool,
    rows: Vec<PostWithAuthorRow>,
) -> sqlx::Result<Vec<PostWithAuthor>> {
    let authors: Vec<(Option<i64>, Option<i64>, i64)> = rows
        .iter()
        .map(|r| (r.author_title_id, r.author_role_id, r.author_total))
        .collect();

    let mut titles = crate::db::titles::resolve_titles_batch(pool, &authors).await?;
    titles.reverse(); // so we can pop in order

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let author_title = titles.pop().unwrap_or(None);
        out.push(PostWithAuthor {
            id: r.id,
            category_id: r.category_id,
            parent_id: r.parent_id,
            author_id: r.author_id,
            author_username: r.author_username,
            author_display_name: r.author_display_name,
            author_picture: r.author_picture,
            author_role: r.author_role,
            title: r.title,
            body: r.body,
            created_at: r.created_at,
            updated_at: r.updated_at,
            deleted_at: r.deleted_at,
            is_locked: r.is_locked,
            is_pinned: r.is_pinned,
            author_color: r.author_color,
            author_signature: r.author_signature,
            author_avatar_path: r.author_avatar_path,
            author_joined: r.author_joined,
            author_total: r.author_total,
            author_title,
            edited_by_username: r.edited_by_username,
            quoted_post_id: r.quoted_post_id,
            quoted_author_username: r.quoted_author_username,
            quoted_body: r.quoted_body,
            quoted_deleted_at: r.quoted_deleted_at,
        });
    }
    Ok(out)
}

pub async fn get_user_profile(
    pool: &SqlitePool,
    username: &str,
) -> sqlx::Result<Option<(User, Option<ResolvedTitle>)>> {
    let user = match get_user_by_username(pool, username).await? {
        None => return Ok(None),
        Some(u) => u,
    };

    let title = crate::db::titles::resolve_title(
        pool,
        user.title_id,
        user.role_id,
        user.post_count.unwrap_or(0),
    )
    .await?;

    Ok(Some((user, title)))
}

// ---------------------------------------------------------------------------
// Users
// ---------------------------------------------------------------------------

pub async fn get_user_by_id(pool: &SqlitePool, id: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "SELECT
            id,
            username,
            display_name,
            picture,
            is_admin,
            color,
            avatar_path,
            created_at,
            role_id,
            signature,
            title_id,
            NULL AS post_count
        FROM users WHERE id = ?"
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn get_user_by_username(pool: &SqlitePool, username: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "SELECT
            u.id,
            u.username,
            u.display_name,
            u.picture,
            u.is_admin,
            u.color,
            u.avatar_path,
            u.created_at,
            u.role_id,
            u.signature,
            u.title_id,
            (SELECT COUNT(*) FROM posts p WHERE p.author_id = u.id) AS post_count
        FROM users u
        WHERE u.username = ?"
    )
    .bind(username)
    .fetch_optional(pool)
    .await
}

pub async fn upsert_user(
    pool: &SqlitePool,
    id: &str,
    username: &str,
    display_name: Option<&str>,
    picture: Option<&str>,
    is_admin: bool,
    color: Option<&str>,
    created_at: &str,
) -> sqlx::Result<User> {
    let is_admin_int = is_admin as i64;
    let role_id: i64 = if is_admin { 2 } else { 1 };

    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM users WHERE id = ?)"
    )
    .bind(id)
    .fetch_one(pool)
    .await?;

    if exists {
        sqlx::query_as(
            "UPDATE users
             SET username = ?,
                 display_name = ?,
                 picture = ?,
                 is_admin = ?,
                 color = ?,
                 role_id = ?
             WHERE id = ?
             RETURNING id, username, display_name, picture, is_admin, color,
                       avatar_path, created_at, role_id, signature, title_id,
                       NULL AS post_count"
        )
        .bind(username)
        .bind(display_name)
        .bind(picture)
        .bind(is_admin_int)
        .bind(color)
        .bind(role_id)
        .bind(id)
        .fetch_one(pool)
        .await
    } else {
        sqlx::query_as(
            "INSERT INTO users
                 (id, username, display_name, picture, is_admin, color, created_at, role_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             RETURNING id, username, display_name, picture, is_admin, color,
                       avatar_path, created_at, role_id, signature, title_id,
                       NULL AS post_count"
        )
        .bind(id)
        .bind(username)
        .bind(display_name)
        .bind(picture)
        .bind(is_admin_int)
        .bind(color)
        .bind(created_at)
        .bind(role_id)
        .fetch_one(pool)
        .await
    }
}

pub async fn update_user_avatar(
    pool: &SqlitePool,
    user_id: &str,
    avatar_path: &str,
) -> sqlx::Result<User> {
    sqlx::query_as(
        "UPDATE users SET avatar_path = ?
         WHERE id = ?
         RETURNING id, username, display_name, picture, is_admin, color, avatar_path, created_at, role_id, signature, title_id, NULL AS post_count"
    )
    .bind(avatar_path)
    .bind(user_id)
    .fetch_one(pool)
    .await
}

pub async fn set_user_role(
    pool: &SqlitePool,
    user_id: &str,
    role_id: i64,
) -> sqlx::Result<User> {
    sqlx::query_as(
        "UPDATE users SET role_id = ?
         WHERE id = ?
         RETURNING id, username, display_name, picture, is_admin, color, avatar_path, created_at, role_id, signature, title_id, NULL AS post_count"
    )
    .bind(role_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
}

pub async fn update_user_signature(
    pool: &SqlitePool,
    user_id: &str,
    signature: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET signature = ? WHERE id = ?")
        .bind(signature)
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Posts
// ---------------------------------------------------------------------------

pub async fn list_threads(pool: &SqlitePool, category_id: i64) -> sqlx::Result<Vec<PostSummary>> {
    sqlx::query_as(
        "SELECT
            p.id,
            p.category_id,
            p.author_id,
            u.username    AS author_username,
            u.display_name AS author_display_name,
            u.picture      AS author_picture,
            u.role_id     AS author_role,
            u.color       AS author_color,
            u.signature   AS author_signature,
            p.title       AS title,
            p.body,
            p.created_at,
            p.updated_at,
            p.deleted_at,
            p.is_locked,
            p.is_pinned,
            COUNT(r.id)   AS reply_count,
            COALESCE(MAX(r.created_at), p.created_at) AS last_post_at,
            COALESCE(lu.username, u.username)         AS last_post_username,
            CASE
                WHEN lu.id IS NOT NULL THEN lu.display_name
                ELSE u.display_name
            END AS last_post_display_name,
            COALESCE(lu.color, u.color)               AS last_post_color
        FROM posts p
        JOIN users u ON u.id = p.author_id
        LEFT JOIN posts r ON r.parent_id = p.id
        LEFT JOIN users lu ON lu.id = (
            SELECT author_id FROM posts
            WHERE parent_id = p.id
            ORDER BY created_at DESC
            LIMIT 1
        )
        WHERE p.category_id = ? AND p.parent_id IS NULL
        GROUP BY p.id
        ORDER BY p.is_pinned DESC, last_post_at DESC"
    )
    .bind(category_id)
    .fetch_all(pool)
    .await
}

pub async fn get_post(pool: &SqlitePool, post_id: i64) -> sqlx::Result<Option<PostWithAuthor>> {
    let row: Option<PostWithAuthorRow> = sqlx::query_as(
        "SELECT
            p.id,
            p.category_id,
            p.parent_id,
            p.author_id,
            u.username    AS author_username,
            u.display_name AS author_display_name,
            u.picture      AS author_picture,
            u.role_id     AS author_role,
            u.color       AS author_color,
            u.signature   AS author_signature,
            u.avatar_path AS author_avatar_path,
            u.created_at  AS author_joined,
            (SELECT COUNT(*) FROM posts WHERE author_id = u.id) AS author_total,
            u.title_id    AS author_title_id,
            u.role_id     AS author_role_id,
            p.title,
            p.body,
            p.created_at,
            p.updated_at,
            p.deleted_at,
            p.is_locked,
            p.is_pinned,
            e.username    AS edited_by_username,
            p.quoted_post_id,
            qu.username   AS quoted_author_username,
            qp.body       AS quoted_body,
            qp.deleted_at AS quoted_deleted_at
        FROM posts p
        JOIN users u ON u.id = p.author_id
        LEFT JOIN users e ON e.id = p.edited_by_user_id
        LEFT JOIN posts qp ON qp.id = p.quoted_post_id
        LEFT JOIN users qu ON qu.id = qp.author_id
        WHERE p.id = ?",
    )
    .bind(post_id)
    .fetch_optional(pool)
    .await?;

    match row {
        None => Ok(None),
        Some(r) => {
            let mut posts = resolve_post_author_titles(pool, vec![r]).await?;
            Ok(posts.pop())
        }
    }
}

pub async fn count_replies(pool: &SqlitePool, parent_id: i64) -> sqlx::Result<i64> {
    let (count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM posts WHERE parent_id = ?"
    )
    .bind(parent_id)
    .fetch_one(pool)
    .await?;
    Ok(count)
}

pub async fn list_replies_page(
    pool: &SqlitePool,
    parent_id: i64,
    limit: i64,
    offset: i64,
) -> sqlx::Result<Vec<PostWithAuthor>> {
    let rows: Vec<PostWithAuthorRow> = sqlx::query_as(
        "SELECT
            p.id,
            p.category_id,
            p.parent_id,
            p.author_id,
            u.username    AS author_username,
            u.display_name AS author_display_name,
            u.picture      AS author_picture,
            u.role_id     AS author_role,
            u.color       AS author_color,
            u.signature   AS author_signature,
            u.avatar_path AS author_avatar_path,
            u.created_at  AS author_joined,
            (SELECT COUNT(*) FROM posts WHERE author_id = u.id) AS author_total,
            u.title_id    AS author_title_id,
            u.role_id     AS author_role_id,
            p.title,
            p.body,
            p.created_at,
            p.updated_at,
            p.deleted_at,
            p.is_locked,
            p.is_pinned,
            e.username    AS edited_by_username,
            p.quoted_post_id,
            qu.username   AS quoted_author_username,
            qp.body       AS quoted_body,
            qp.deleted_at AS quoted_deleted_at
        FROM posts p
        JOIN users u ON u.id = p.author_id
        LEFT JOIN users e ON e.id = p.edited_by_user_id
        LEFT JOIN posts qp ON qp.id = p.quoted_post_id
        LEFT JOIN users qu ON qu.id = qp.author_id
        WHERE p.parent_id = ?
        ORDER BY p.created_at ASC
        LIMIT ? OFFSET ?",
    )
    .bind(parent_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    resolve_post_author_titles(pool, rows).await
}

pub async fn create_thread(
    pool: &SqlitePool,
    category_id: i64,
    author_id: &str,
    title: &str,
    body: &str,
) -> sqlx::Result<Post> {
    sqlx::query_as(
        "INSERT INTO posts (category_id, author_id, title, body)
         VALUES (?, ?, ?, ?)
         RETURNING id, category_id, parent_id, author_id, title, body,
                   created_at, updated_at, deleted_at, is_locked, is_pinned, quoted_post_id"
    )
    .bind(category_id)
    .bind(author_id)
    .bind(title)
    .bind(body)
    .fetch_one(pool)
    .await
}

pub async fn create_reply(
    pool: &SqlitePool,
    category_id: i64,
    parent_id: i64,
    author_id: &str,
    body: &str,
    quoted_post_id: Option<i64>,
) -> sqlx::Result<Post> {
    sqlx::query_as(
        "INSERT INTO posts (category_id, parent_id, author_id, body, quoted_post_id)
         VALUES (?, ?, ?, ?, ?)
         RETURNING id, category_id, parent_id, author_id, title, body,
                   created_at, updated_at, deleted_at, is_locked, is_pinned, quoted_post_id"
    )
    .bind(category_id)
    .bind(parent_id)
    .bind(author_id)
    .bind(body)
    .bind(quoted_post_id)
    .fetch_one(pool)
    .await
}

pub async fn soft_delete_post(pool: &SqlitePool, post_id: i64) -> sqlx::Result<bool> {
    let rows = sqlx::query(
        "UPDATE posts SET deleted_at = datetime('now') WHERE id = ? AND deleted_at IS NULL"
    )
    .bind(post_id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows > 0)
}

// ---------------------------------------------------------------------------
// Post editing
// ---------------------------------------------------------------------------

pub async fn update_post(
    pool: &SqlitePool,
    post_id: i64,
    title: Option<&str>,
    body: &str,
    editor_id: &str,
) -> sqlx::Result<bool> {
    let rows = match title {
        Some(t) => {
            sqlx::query(
                "UPDATE posts
                 SET title = ?, body = ?, updated_at = datetime('now'), edited_by_user_id = ?
                 WHERE id = ? AND deleted_at IS NULL"
            )
            .bind(t)
            .bind(body)
            .bind(editor_id)
            .bind(post_id)
            .execute(pool)
            .await?
            .rows_affected()
        }
        None => {
            sqlx::query(
                "UPDATE posts
                 SET body = ?, updated_at = datetime('now'), edited_by_user_id = ?
                 WHERE id = ? AND deleted_at IS NULL"
            )
            .bind(body)
            .bind(editor_id)
            .bind(post_id)
            .execute(pool)
            .await?
            .rows_affected()
        }
    };
    Ok(rows > 0)
}

pub async fn move_thread(
    pool: &SqlitePool,
    post_id: i64,
    new_category_id: i64,
) -> sqlx::Result<bool> {
    let mut tx = pool.begin().await?;

    let thread_rows = sqlx::query(
        "UPDATE posts SET category_id = ?
         WHERE id = ? AND parent_id IS NULL AND deleted_at IS NULL"
    )
    .bind(new_category_id)
    .bind(post_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();

    if thread_rows == 0 {
        tx.rollback().await?;
        return Ok(false);
    }

    sqlx::query(
        "UPDATE posts SET category_id = ?
         WHERE parent_id = ?"
    )
    .bind(new_category_id)
    .bind(post_id)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Pinning
// ---------------------------------------------------------------------------

pub async fn set_post_pinned(
    pool: &SqlitePool,
    post_id: i64,
    pinned: bool,
) -> sqlx::Result<bool> {
    let rows = sqlx::query(
        "UPDATE posts SET is_pinned = ?
         WHERE id = ? AND parent_id IS NULL"
    )
    .bind(pinned as i64)
    .bind(post_id)
    .execute(pool)
    .await?
    .rows_affected();
    Ok(rows > 0)
}
