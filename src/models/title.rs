// src/models/title.rs

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Title {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub min_posts: Option<i64>,
    pub role_id: Option<i64>,
    pub priority: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedTitle {
    pub id: i64,
    pub name: String,
    pub kind: String,
}

impl From<Title> for ResolvedTitle {
    fn from(t: Title) -> Self {
        Self {
            id: t.id,
            name: t.name,
            kind: t.kind,
        }
    }
}
