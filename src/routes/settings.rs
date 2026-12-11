use std::io::Cursor;
use std::time::{Duration, Instant};
use std::sync::Arc;

use axum::{
    body::Bytes,
    extract::{Multipart, State, Form},
    response::{Html, Redirect},
};
use gif::{DecodeOptions, Encoder, Frame, Repeat};
use image::{imageops::FilterType, ImageFormat, RgbaImage};
use tera::Context;
use tokio::fs;
use serde::Deserialize;

use crate::{auth::{RequireUser, set_session_user}, db, error::AppError, render::render, AppState};

const AVATAR_SIZE: u32 = 100;
const AVATAR_DIR: &str = "uploads/avatars";

const GIF_MAX_FRAMES: usize = 60;
const MAX_SOURCE_DIM: u32 = 4096;

pub async fn settings_page(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
) -> Result<Html<String>, AppError> {
    let start = Instant::now();
    let mut ctx = Context::new();
    ctx.insert("current_user", &user);

    let buckets = db::notifications::list_for_user(&state.pool, &user.id).await?;
    let unread_count = buckets.iter().filter(|b| b.read_at.is_none()).count() as i64;
    
    Ok(Html(render(&state.tera, "settings.html", &mut ctx, start, Some(unread_count))?))
}

#[derive(Deserialize)]
pub struct SignatureForm {
    pub signature: String,
}

fn is_gif(data: &[u8]) -> bool {
    data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a")
}

fn crop_and_resize_rgba(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, AppError> {
    let expected = (width * height * 4) as usize;
    if pixels.len() != expected {
        return Err(AppError::BadRequest(format!(
            "GIF frame buffer size mismatch: expected {expected} bytes for {width}\u{00d7}{height}, got {}",
            pixels.len()
        )));
    }

    let img = RgbaImage::from_raw(width, height, pixels.to_vec())
        .ok_or_else(|| AppError::Internal("RgbaImage::from_raw failed".into()))?;

    let side = width.min(height);
    let x = (width - side) / 2;
    let y = (height - side) / 2;

    let cropped = image::imageops::crop_imm(&img, x, y, side, side).to_image();
    let resized = image::imageops::resize(&cropped, AVATAR_SIZE, AVATAR_SIZE, FilterType::Lanczos3);
    Ok(resized.into_raw())
}

async fn delete_stale_avatar(user_id: &str, saved_ext: &str) {
    let stale_ext = if saved_ext == "gif" { "jpg" } else { "gif" };
    let stale_path = format!("{}/{}.{}", AVATAR_DIR, user_id, stale_ext);
    let _ = fs::remove_file(&stale_path).await;
}

fn process_gif(data: &[u8]) -> Result<Vec<u8>, AppError> {
    let mut options = DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);

    let mut decoder = options
        .read_info(Cursor::new(data))
        .map_err(|e| AppError::BadRequest(format!("invalid GIF: {e}")))?;

    let src_width = decoder.width() as u32;
    let src_height = decoder.height() as u32;

    if src_width > MAX_SOURCE_DIM || src_height > MAX_SOURCE_DIM {
        return Err(AppError::BadRequest(format!(
            "GIF dimensions too large (max {MAX_SOURCE_DIM}px)"
        )));
    }

    struct RawFrame {
        rgba: Vec<u8>,
        delay: u16, // centiseconds
    }

    let mut raw_frames: Vec<RawFrame> = Vec::new();

    let mut canvas = vec![0u8; (src_width * src_height * 4) as usize];

    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|e| AppError::Internal(format!("GIF decode error: {e}")))?
    {
        if raw_frames.len() >= GIF_MAX_FRAMES {
            break;
        }

        let fx = frame.left as u32;
        let fy = frame.top as u32;
        let fw = frame.width as u32;
        let fh = frame.height as u32;

        let buf_pixels = frame.buffer.len() / 4;
        let actual_fh = if fw > 0 { (buf_pixels as u32).min(fh * fw) / fw } else { 0 };

        for row in 0..actual_fh {
            for col in 0..fw {
                let src_idx = ((row * fw + col) * 4) as usize;
                // skip if this pixel falls outside the buffer.
                if src_idx + 4 > frame.buffer.len() {
                    continue;
                }
                let dst_x = fx + col;
                let dst_y = fy + row;
                if dst_x >= src_width || dst_y >= src_height {
                    continue;
                }
                let dst_idx = ((dst_y * src_width + dst_x) * 4) as usize;
                // skip if this pixel falls outside the canvas.
                if dst_idx + 4 > canvas.len() {
                    continue;
                }

                let alpha = frame.buffer[src_idx + 3];
                if alpha > 0 {
                    canvas[dst_idx..dst_idx + 4]
                        .copy_from_slice(&frame.buffer[src_idx..src_idx + 4]);
                }
            }
        }

        let processed = crop_and_resize_rgba(&canvas, src_width, src_height)?;

        raw_frames.push(RawFrame {
            rgba: processed,
            delay: frame.delay,
        });
    }

    if raw_frames.is_empty() {
        return Err(AppError::BadRequest("GIF contained no frames".into()));
    }

    let mut out_buf: Vec<u8> = Vec::new();
    {
        let mut encoder = Encoder::new(
            &mut out_buf,
            AVATAR_SIZE as u16,
            AVATAR_SIZE as u16,
            &[],
        )
        .map_err(|e| AppError::Internal(format!("GIF encoder init failed: {e}")))?;

        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|e| AppError::Internal(format!("GIF repeat failed: {e}")))?;

        for raw in &raw_frames {
            let mut out_frame = Frame::from_rgba_speed(
                AVATAR_SIZE as u16,
                AVATAR_SIZE as u16,
                &mut raw.rgba.clone(),
                10,
            );
            out_frame.delay = raw.delay;

            encoder
                .write_frame(&out_frame)
                .map_err(|e| AppError::Internal(format!("GIF frame write failed: {e}")))?;
        }
    }

    Ok(out_buf)
}

fn process_static_image(data: &[u8]) -> Result<Vec<u8>, AppError> {
    let reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| AppError::BadRequest(format!("invalid image: {e}")))?;

    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| AppError::BadRequest(format!("invalid image: {e}")))?;

    if width > MAX_SOURCE_DIM || height > MAX_SOURCE_DIM {
        return Err(AppError::BadRequest(format!(
            "image dimensions too large (max {MAX_SOURCE_DIM}px)"
        )));
    }

    let img = image::load_from_memory(data)
        .map_err(|e| AppError::BadRequest(format!("invalid image: {e}")))?;

    let (w, h) = (img.width(), img.height());
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    let cropped = img.crop_imm(x, y, side, side);
    let resized = cropped.resize_exact(AVATAR_SIZE, AVATAR_SIZE, FilterType::Lanczos3);

    let mut buf: Vec<u8> = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut buf), ImageFormat::Jpeg)
        .map_err(|e| AppError::Internal(format!("failed to encode image: {e}")))?;

    Ok(buf)
}

pub async fn upload_avatar_handler(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
    session: tower_sessions::Session,
    mut multipart: Multipart,
) -> Result<Redirect, AppError> {
    let data: Bytes = loop {
        match multipart.next_field().await.map_err(|e| {
            AppError::Internal(format!("multipart error: {e}"))
        })? {
            None => return Err(AppError::BadRequest("no avatar field found".into())),
            Some(field) if field.name() == Some("avatar") => {
                break field.bytes().await.map_err(|e| {
                    AppError::Internal(format!("failed to read field bytes: {e}"))
                })?;
            }
            Some(_) => continue,
        }
    };

    if data.is_empty() {
        return Err(AppError::BadRequest("avatar field was empty".into()));
    }

    if data.len() > 8 * 1024 * 1024 {
        return Err(AppError::BadRequest("avatar file is too large".into()));
    }

    if !crate::ratelimit::allow(&format!("avatar:{}", user.id), 5, Duration::from_secs(60)) {
        return Err(AppError::RateLimited);
    }

    let (file_bytes, ext) = if is_gif(&data) {
        (process_gif(&data)?, "gif")
    } else {
        (process_static_image(&data)?, "jpg")
    };

    fs::create_dir_all(AVATAR_DIR)
        .await
        .map_err(|e| AppError::Internal(format!("failed to create avatar dir: {e}")))?;

    let filename = format!("{}.{}", user.id, ext);
    let file_path = format!("{}/{}", AVATAR_DIR, filename);

    delete_stale_avatar(&user.id.to_string(), ext).await;

    fs::write(&file_path, &file_bytes)
        .await
        .map_err(|e| AppError::Internal(format!("failed to write avatar: {e}")))?;

    let url_path = format!("avatars/{}", filename);

    let updated_user = db::update_user_avatar(&state.pool, &user.id, &url_path).await?;

    let session_user = crate::models::user::SessionUser::from(updated_user);
    set_session_user(&session, &session_user)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(Redirect::to("/settings"))
}

pub async fn set_signature_handler(
    State(state): State<Arc<AppState>>,
    RequireUser(user): RequireUser,
    session: tower_sessions::Session,
    Form(form): Form<SignatureForm>,
) -> Result<Redirect, AppError> {
    let signature = form.signature.trim();

    if signature.len() > 500 {
        return Err(AppError::BadRequest("signature too long".into()));
    }

    if !crate::ratelimit::allow(&format!("signature:{}", user.id), 10, Duration::from_secs(60)) {
        return Err(AppError::RateLimited);
    }

    db::update_user_signature(
        &state.pool,
        &user.id,
        signature,
    )
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;

    let updated_user = db::get_user_by_id(&state.pool, &user.id)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
        .ok_or_else(|| AppError::Internal("user not found".into()))?;

    let session_user = crate::models::user::SessionUser::from(updated_user);

    set_session_user(&session, &session_user)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    Ok(Redirect::to("/settings"))
}
