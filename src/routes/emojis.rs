use axum::response::Html;
use std::fmt::Write;

use crate::error::AppError;
use crate::filters::emoji::scan_emoji_names;

pub async fn emoji_list() -> Result<Html<String>, AppError> {
    let names = scan_emoji_names();

    let mut html = String::with_capacity(names.len() * 64);

    for name in names {
        let _ = write!(
            html,
            r#"<button type="button" class="emoji-btn" data-name="{0}" title=":{0}:"><img src="/static/emojis/{0}.gif" alt=":{0}:" class="emoji"></button>"#,
            name
        );
    }

    Ok(Html(html))
}
