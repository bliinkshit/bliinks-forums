// src/db/permissions.rs
//
// All database interaction for the RBAC system.
// Routes call `load_resolved` once per resource, then pass the result to
// `permissions::require` or `permissions::can`.

use sqlx::SqlitePool;

use crate::permissions::{ResolvedPerms, ResourceType};

pub async fn load_resolved(
    pool: &SqlitePool,
    role_id: Option<i64>,
    resource_type: ResourceType,
    resource_id: i64,
) -> sqlx::Result<ResolvedPerms> {
    let role_id = match role_id {
        Some(id) => id,
        // Guest — no role, no grants. permissions::require handles guests
        // before ever consulting ResolvedPerms.
        None => return Ok(ResolvedPerms::default()),
    };

    let rtype = resource_type.as_str();

    // LEFT JOIN against resource_overrides to filter out revoked scopes in a
    // single pass. A granted=0 row causes o.permission_id to be non-NULL,
    // which the WHERE clause excludes. A second UNION leg picks up any
    // explicit grant overrides not in the base role_permissions.
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT p.scope
         FROM role_permissions rp
         JOIN permissions p ON p.id = rp.permission_id
         LEFT JOIN resource_overrides o
               ON  o.permission_id = p.id
               AND o.resource_type = ?
               AND o.resource_id   = ?
               AND o.role_id       = ?
               AND o.granted       = 0
         WHERE rp.role_id      = ?
           AND p.resource_type = ?
           AND o.permission_id IS NULL
         UNION
         SELECT p.scope
         FROM resource_overrides o
         JOIN permissions p ON p.id = o.permission_id
         WHERE o.resource_type = ?
           AND o.resource_id   = ?
           AND o.role_id       = ?
           AND o.granted       = 1
           AND p.resource_type = ?"
    )
    .bind(rtype)        // LEFT JOIN: o.resource_type
    .bind(resource_id)  // LEFT JOIN: o.resource_id
    .bind(role_id)      // LEFT JOIN: o.role_id
    .bind(role_id)      // WHERE: rp.role_id
    .bind(rtype)        // WHERE: p.resource_type
    .bind(rtype)        // UNION: o.resource_type
    .bind(resource_id)  // UNION: o.resource_id
    .bind(role_id)      // UNION: o.role_id
    .bind(rtype)        // UNION: p.resource_type
    .fetch_all(pool)
    .await?;

    Ok(ResolvedPerms {
        allowed: rows.into_iter().map(|(s,)| s).collect(),
    })
}

// ---------------------------------------------------------------------------
// Override management (admin routes)
// ---------------------------------------------------------------------------

/// Upsert a resource-level permission override.
/// `granted = true`  → explicitly grant a scope (even if not in role_permissions).
/// `granted = false` → explicitly revoke a scope (even if in role_permissions).
pub async fn set_override(
    pool: &SqlitePool,
    resource_type: ResourceType,
    resource_id: i64,
    scope: &str,
    role_id: i64,
    granted: bool,
) -> sqlx::Result<()> {
    let (permission_id,): (i64,) = sqlx::query_as(
        "SELECT id FROM permissions WHERE scope = ? AND resource_type = ?"
    )
    .bind(scope)
    .bind(resource_type.as_str())
    .fetch_optional(pool)
    .await?
    .ok_or(sqlx::Error::RowNotFound)?;

    sqlx::query(
        "INSERT INTO resource_overrides (resource_type, resource_id, permission_id, role_id, granted)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT (resource_type, resource_id, permission_id, role_id)
         DO UPDATE SET granted = excluded.granted"
    )
    .bind(resource_type.as_str())
    .bind(resource_id)
    .bind(permission_id)
    .bind(role_id)
    .bind(granted as i64)
    .execute(pool)
    .await?;

    Ok(())
}

/// Remove a resource-level override, restoring the role's default behaviour.
pub async fn clear_override(
    pool: &SqlitePool,
    resource_type: ResourceType,
    resource_id: i64,
    scope: &str,
    role_id: i64,
) -> sqlx::Result<bool> {
    let rows = sqlx::query(
        "DELETE FROM resource_overrides
         WHERE resource_type = ?
           AND resource_id   = ?
           AND role_id       = ?
           AND permission_id = (
               SELECT id FROM permissions WHERE scope = ? AND resource_type = ?
           )"
    )
    .bind(resource_type.as_str())
    .bind(resource_id)
    .bind(role_id)
    .bind(scope)
    .bind(resource_type.as_str())
    .execute(pool)
    .await?
    .rows_affected();

    Ok(rows > 0)
}

/// List all active overrides on a resource. Useful for admin UIs.
pub async fn list_overrides(
    pool: &SqlitePool,
    resource_type: ResourceType,
    resource_id: i64,
) -> sqlx::Result<Vec<OverrideRow>> {
    sqlx::query_as(
        "SELECT ro.resource_type, ro.resource_id, p.scope, r.name AS role_name, ro.granted
         FROM resource_overrides ro
         JOIN permissions p ON p.id = ro.permission_id
         JOIN roles       r ON r.id = ro.role_id
         WHERE ro.resource_type = ? AND ro.resource_id = ?
         ORDER BY r.name, p.scope"
    )
    .bind(resource_type.as_str())
    .bind(resource_id)
    .fetch_all(pool)
    .await
}

#[derive(Debug, sqlx::FromRow, serde::Serialize)]
pub struct OverrideRow {
    pub resource_type: String,
    pub resource_id: i64,
    pub scope: String,
    pub role_name: String,
    pub granted: bool,
}

/// Revoke `reply` from the user role on this thread and set the display flag.
pub async fn lock_post(pool: &SqlitePool, post_id: i64) -> sqlx::Result<()> {
    set_override(pool, ResourceType::Post, post_id, "reply", 1, false).await?;
    sqlx::query("UPDATE posts SET is_locked = 1 WHERE id = ?")
        .bind(post_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Restore `reply` for the user role on this thread and clear the display flag.
pub async fn unlock_post(pool: &SqlitePool, post_id: i64) -> sqlx::Result<()> {
    clear_override(pool, ResourceType::Post, post_id, "reply", 1).await?;
    sqlx::query("UPDATE posts SET is_locked = 0 WHERE id = ?")
        .bind(post_id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Revoke `post` from the user role on this category (read-only) or restore it.
pub async fn set_category_readonly(
    pool: &SqlitePool,
    category_id: i64,
    readonly: bool,
) -> sqlx::Result<()> {
    if readonly {
        set_override(pool, ResourceType::Category, category_id, "post", 1, false).await
    } else {
        clear_override(pool, ResourceType::Category, category_id, "post", 1).await?;
        Ok(())
    }
}
