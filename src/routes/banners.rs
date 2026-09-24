use axum::response::Redirect;
use rand::seq::SliceRandom;
use tokio::fs;

use crate::error::AppError;

pub async fn random_banner() -> Result<Redirect, AppError> {
    let mut entries = fs::read_dir("static/banners").await
        .map_err(|e| AppError::Internal(format!("failed to read banners dir: {e}")))?;

    let mut files: Vec<String> = Vec::new();

    while let Some(entry) = entries.next_entry().await
        .map_err(|e| AppError::Internal(format!("failed to read entry: {e}")))?
    {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                files.push(name.to_owned());
            }
        }
    }

    let chosen = files
        .choose(&mut rand::thread_rng())
        .ok_or_else(|| AppError::NotFound)?;

    Ok(Redirect::to(&format!("/static/banners/{}", chosen)))
}