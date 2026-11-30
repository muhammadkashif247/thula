//! Thulla game server: REST + WebSocket on top of `thulla_engine`.

pub mod room;
pub mod routes;
pub mod sounds;
pub mod timers;
pub mod ws;

pub use routes::{app, AppState};

use tokio::net::TcpListener;

/// Serves the application on an already-bound listener until it errors or shuts down.
pub async fn serve(listener: TcpListener, state: AppState) -> std::io::Result<()> {
    axum::serve(listener, app(state)).await
}
