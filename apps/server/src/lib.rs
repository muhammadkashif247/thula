//! Thulla game server: REST + WebSocket on top of `thulla_engine`.

pub mod room;
pub mod routes;
pub mod sounds;
pub mod timers;
pub mod web;
pub mod ws;

pub use routes::{app, AppState};

use std::path::Path;

use axum::Router;
use tokio::net::TcpListener;

/// The full router: API, plus the built web app when `web_dist` is given.
pub fn build_app(state: AppState, web_dist: Option<&Path>) -> Router {
    match web_dist {
        Some(dir) => web::with_static_site(app(state), dir),
        None => app(state),
    }
}

/// Serves the API only on an already-bound listener until it errors or shuts down.
pub async fn serve(listener: TcpListener, state: AppState) -> std::io::Result<()> {
    axum::serve(listener, app(state)).await
}

/// Serves the API and, if given, the built web app.
pub async fn serve_with_web(
    listener: TcpListener,
    state: AppState,
    web_dist: Option<&Path>,
) -> std::io::Result<()> {
    axum::serve(listener, build_app(state, web_dist)).await
}
