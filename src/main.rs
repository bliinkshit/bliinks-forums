// src/main.rs
mod cfg;
mod db;
mod error;
mod middleware;
mod oauth;
mod render;
mod routes;
mod session;
mod helpers;

use axum::{
    extract::{DefaultBodyLimit, Request},
    middleware as axum_middleware,
    routing::get,
    Router,
};
use reqwest::Client;
use sqlx::SqlitePool;
use std::sync::Arc;
use tera::Tera;
use tower_http::trace::TraceLayer;
use tracing::{info, warn};
use tracing_subscriber::{fmt, EnvFilter};
use std::net::SocketAddr;

use cfg::CONFIG;
use db::init_pool;
use error::AppError;
use session::delete_expired;

pub struct AppState {
    pub tera: Tera,
    pub pool: SqlitePool,
    pub http: Client,
}

async fn inject_pool(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
    mut req: Request,
    next: axum_middleware::Next,
) -> axum::response::Response {
    req.extensions_mut().insert(state.pool.clone());
    next.run(req).await
}

#[tokio::main]
async fn main() -> Result<(), AppError> {
    fmt().with_env_filter(EnvFilter::new("bliinks_forums=debug,tower_http=debug")).init();

    if CONFIG.general.dev {
        warn!("DEV_MODE is enabled");
    }

    let pool  = init_pool(&CONFIG.database.url).await?;
    let tera  = Tera::new("templates/**/*")?;
    let http  = Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let state = Arc::new(AppState { tera, pool, http });
    let pool  = state.pool.clone();

    tokio::spawn({
        let cleanup_pool = state.pool.clone();
        async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(3600));
            loop {
                interval.tick().await;
                delete_expired(&cleanup_pool).await;
            }
        }
    });

    let login_routes = Router::new()
        .route("/auth/login", get(routes::oauth::handle_login))
        .layer(middleware::auth_rate_limiter())
        .layer(axum_middleware::from_fn(middleware::redirect_if_authed));

    let callback_route = Router::new()
        .route("/auth/callback", get(routes::oauth::handle_callback))
        .layer(axum_middleware::from_fn(middleware::redirect_if_authed));

    let protected_routes = Router::new()
        .route("/auth/logout", get(routes::oauth::handle_logout))
        .layer(axum_middleware::from_fn(middleware::require_auth));

    let app = Router::new()
        .route("/",     get(routes::index::render_index))
        .route("/auth", get(|| async { axum::response::Redirect::to("/auth/login") }))
        .merge(login_routes)
        .merge(callback_route)
        .merge(protected_routes)
        .fallback(routes::serve::static_or_error)
        .layer(DefaultBodyLimit::max(5 * 1024 * 1024))
        .layer(middleware::timeout_layer())
        .layer(axum_middleware::from_fn(middleware::security_headers))
        .layer(axum_middleware::from_fn_with_state(state.clone(), inject_pool))
        .with_state(state);

    let app = if CONFIG.general.dev {
        app.layer(TraceLayer::new_for_http())
    } else {
        app
    };

    let listener = tokio::net::TcpListener::bind(CONFIG.server.addr()).await?;
    info!("listening on http://{}", CONFIG.server.addr());

    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
            info!("shutdown signal received, draining connections...");
        })
        .await?;

    info!("closing database pool...");
    pool.close().await;
    info!("goodbye~");

    Ok(())
}
