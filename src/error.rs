// src/error.rs
use axum::{http::StatusCode, response::{IntoResponse, Response}};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("database error: {0}")]
    Db(#[from] sqlx::Error),

    #[error("template error: {0}")]
    Template(#[from] tera::Error),

    #[error("internal error: {0}")]
    Internal(String),

    #[error("not found")]
    NotFound,

    #[error("forbidden")]
    Forbidden,

    #[error("bad request: {0}")]
    BadRequest(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match &self {
            AppError::NotFound   => (StatusCode::NOT_FOUND, self.to_string()),
            AppError::Forbidden  => (StatusCode::FORBIDDEN, self.to_string()),
            AppError::Db(e)      => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            AppError::Template(e)=> (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            AppError::Internal(e)=> (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
        };
        (status, msg).into_response()
    }
}
