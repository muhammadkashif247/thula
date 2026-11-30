//! Thulla game server: REST + WebSocket on top of `thulla_engine`.

pub mod limits;
pub mod room;
pub mod routes;
pub mod sounds;
pub mod timers;
pub mod web;
pub mod ws;

pub use limits::Limits;
pub use routes::{app, AppState};

use std::{net::SocketAddr, path::Path};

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
/// Also starts the cleanup sweeper.
pub async fn serve(listener: TcpListener, state: AppState) -> std::io::Result<()> {
    timers::spawn_cleanup(state.clone());
    axum::serve(
        listener,
        app(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}

/// Serves the API and, if given, the built web app. Also starts the cleanup sweeper.
pub async fn serve_with_web(
    listener: TcpListener,
    state: AppState,
    web_dist: Option<&Path>,
) -> std::io::Result<()> {
    timers::spawn_cleanup(state.clone());
    axum::serve(
        listener,
        build_app(state, web_dist).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}
