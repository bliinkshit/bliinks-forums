mod auth;
mod db;
mod filters;
mod error;
mod models;
mod render;
mod routes;
mod permissions;
mod cfg;
mod middleware;
mod ratelimit;

use std::sync::Arc;
use axum::{
    routing::{get, post},
    Router,
};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use tera::Tera;
use time::Duration;
use tower_sessions::{Expiry, SessionManagerLayer, cookie::SameSite};
use tower_sessions_sqlx_store::SqliteStore;
use tracing_subscriber;
use tracing::info;
use tower_http::services::ServeDir;
use crate::filters::bbcode::BbcodeFilter;
use cfg::CONFIG;

pub struct AppState {
    pub pool: SqlitePool,
    pub tera: Tera,
    pub oauth_authorize_url: String,
    pub oauth_token_url: String,
    pub oauth_userinfo_url: String,
    pub oauth_revoke_url: String,
    pub oauth_client_id: String,
    pub oauth_client_secret: String,
    pub oauth_redirect_uri: String,
    pub emojis: Vec<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt().init();

    if CONFIG.general.dev {
        tracing::warn!("DEV_MODE is enabled — /auth/dev-login is active");
    }

    let opts = SqliteConnectOptions::new()
        .filename("forum.db")
        .create_if_missing(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(opts)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    info!("database migrations applied");

    let session_store = SqliteStore::new(pool.clone());
    session_store.migrate().await?;

    let secure_cookies = CONFIG.general.secure_cookies.unwrap_or(!CONFIG.general.dev);
    let session_layer = SessionManagerLayer::new(session_store)
        .with_secure(secure_cookies)
        .with_http_only(true)
        .with_same_site(SameSite::Lax)
        .with_expiry(Expiry::OnInactivity(Duration::days(14)));

    let mut tera = Tera::new("templates/**/*.html")?;
    tera.register_filter("bbcode", BbcodeFilter);
    tera.register_filter("emojis", filters::emoji::build_emoji_filter());

    let state = Arc::new(AppState {
        pool,
        tera,
        oauth_authorize_url: format!("{}/oauth/authorize", CONFIG.oauth.base_url.trim_end_matches('/')),
        oauth_token_url:     format!("{}/oauth/token",     CONFIG.oauth.base_url.trim_end_matches('/')),
        oauth_userinfo_url:  format!("{}/oauth/userinfo",  CONFIG.oauth.base_url.trim_end_matches('/')),
        oauth_revoke_url:    format!("{}/oauth/token/revoke", CONFIG.oauth.base_url.trim_end_matches('/')),
        oauth_client_id:     CONFIG.oauth.client_id.clone(),
        oauth_client_secret: CONFIG.oauth.client_secret.clone(),
        oauth_redirect_uri:  CONFIG.oauth.redirect_uri.clone(),
        emojis: crate::filters::emoji::scan_emoji_names(),
    });

    let app = Router::new()
        .route("/", get(routes::categories::index))
        .route("/categories/:slug", get(routes::categories::show))
        .route("/categories/:slug/new", get(routes::categories::new_thread_form))
        .route("/categories/:slug/posts", post(routes::posts::create_thread))
        .route("/categories/:slug/posts/:post_id", get(routes::posts::show))
        .route("/categories/:slug/posts/:post_id/:page", get(routes::posts::show_paged))
        .route("/categories/:slug/posts/:post_id/replies", post(routes::posts::create_reply))
        .route("/categories/:slug/posts/:post_id/edit", post(routes::posts::edit_post))
        .route("/login", get(routes::auth_routes::login_page))
        .route("/auth/callback", get(routes::auth_routes::oauth_callback))
        .route("/logout", post(routes::auth_routes::logout))
        .route("/settings", get(routes::settings::settings_page))
        .route("/settings/avatar", post(routes::settings::upload_avatar_handler))
        .route("/settings/signature", post(routes::settings::set_signature_handler))
        .route("/admin/categories/new", get(routes::admin::new_category_form))
        .route("/admin/categories/new/:id", get(routes::admin::new_subcategory_form))
        .route("/admin/categories", post(routes::admin::create_category))
        .route("/admin/categories/:id/edit", get(routes::admin::edit_category_form).post(routes::admin::update_category))
        .route("/admin/categories/:id/delete", post(routes::admin::delete_category))
        .route("/admin/posts/:post_id/delete", post(routes::admin::delete_post))
        .route("/admin/categories/:id/toggle-readonly", post(routes::admin::toggle_category_readonly))
        .route("/admin/posts/:post_id/toggle-lock", post(routes::admin::toggle_post_lock))
        .route("/admin/posts/:post_id/toggle-pin", post(routes::admin::toggle_post_pin))
        .route("/users/:username", get(routes::users::profile))
        .route("/banners/random", get(routes::banners::random_banner))
        .route("/emojis", get(routes::emojis::emoji_list))
        .route("/notifications", get(routes::notifications::index))
        .route("/notifications/:id/read", post(routes::notifications::mark_read))
        .nest_service("/static", ServeDir::new("static"))
        .nest_service("/uploads", ServeDir::new("uploads"));

    let app = app
        .with_state(state)
        .layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024))
        .layer(session_layer)
        .layer(axum::middleware::from_fn(middleware::csrf_protect))
        .layer(axum::middleware::from_fn(middleware::security_headers));

    info!("listening on http://{}", CONFIG.server.addr());

    let listener = tokio::net::TcpListener::bind(CONFIG.server.addr()).await?;
    axum::serve(listener, app).await?;

    Ok(())
}
