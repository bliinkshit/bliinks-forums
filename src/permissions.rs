// src/permissions.rs
//
// Permission checking for the forum.
//
// Design:
//   - `is_admin` on `SessionUser` is ONLY set at login time from the OAuth
//     provider. It is not used for access control anywhere in this module.
//   - Role-based access is determined entirely by `role_id` (2 = admin, 1 = user).
//   - Admin role (id=2) is a hard bypass — role_permissions gives admins
//     everything, but we also short-circuit here for clarity and safety.
//   - For non-admins, we resolve: base role_permissions → resource_overrides.
//   - All DB interaction lives in `db::permissions`.
//
// Usage in a route:
//
//   let perms = db::permissions::load_resolved(&pool, user.effective_role_id(),
//                   ResourceType::Category, category.id).await?;
//   permissions::require(Action::Post, &perms, user.as_ref())?;

use crate::{error::AppError, models::user::SessionUser};

// ---------------------------------------------------------------------------
// Vocabulary types
// ---------------------------------------------------------------------------

/// The action being attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Read,
    Post,   // create a new thread in a category
    Reply,  // post a reply in a thread
    Lock,
    Delete,
    Edit,   // edit a post's title / body (ownership enforced in the route)
}

impl Action {
    pub fn as_scope(self) -> &'static str {
        match self {
            Action::Read   => "read",
            Action::Post   => "post",
            Action::Reply  => "reply",
            Action::Lock   => "lock",
            Action::Delete => "delete",
            Action::Edit   => "edit",
        }
    }
}

/// The resource the action targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceType {
    Category,
    Post,
}

impl ResourceType {
    pub fn as_str(self) -> &'static str {
        match self {
            ResourceType::Category => "category",
            ResourceType::Post     => "post",
        }
    }
}

// ---------------------------------------------------------------------------
// Resolved permissions
// ---------------------------------------------------------------------------

/// The effective permission set for one (role, resource) pair,
/// after merging base role_permissions with any resource_overrides.
/// Constructed by `db::permissions::load_resolved`.
#[derive(Debug, Clone, Default)]
pub struct ResolvedPerms {
    pub allowed: Vec<String>,
}

impl ResolvedPerms {
    pub fn allows(&self, action: Action) -> bool {
        self.allowed.iter().any(|s| s == action.as_scope())
    }
}

// ---------------------------------------------------------------------------
// Role helpers
// ---------------------------------------------------------------------------

pub const ROLE_USER:  i64 = 1;
pub const ROLE_ADMIN: i64 = 2;

/// Returns true if the user holds the admin role.
/// This is the single place that defines what "admin" means at runtime —
/// role_id, not the is_admin boolean.
pub fn is_admin(user: Option<&SessionUser>) -> bool {
    user.and_then(|u| u.role_id).map(|id| id == ROLE_ADMIN).unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Returns `Ok(())` if the action is permitted, `Err(AppError::Forbidden)` otherwise.
///
/// - Admin role bypasses all resource-level checks.
/// - Guests (None) may only Read; all write actions are Forbidden.
/// - Logged-in non-admins are checked against `perms`.
pub fn require(
    action: Action,
    perms: &ResolvedPerms,
    user: Option<&SessionUser>,
) -> Result<(), AppError> {
    if is_admin(user) {
        return Ok(());
    }

    if user.is_none() {
        return if action == Action::Read && perms.allows(Action::Read) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        };
    }

    if perms.allows(action) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// Boolean convenience wrapper around `require`. Use in routes when building
/// template context (e.g. `can_reply`, `can_post`).
pub fn can(
    action: Action,
    perms: &ResolvedPerms,
    user: Option<&SessionUser>,
) -> bool {
    require(action, perms, user).is_ok()
}

/// Require the admin role specifically. Used for admin-only routes that are
/// not resource-scoped (e.g. category management, post deletion).
pub fn require_admin(user: &SessionUser) -> Result<(), AppError> {
    if is_admin(Some(user)) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}
