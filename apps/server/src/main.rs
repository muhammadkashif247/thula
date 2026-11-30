use std::path::Path;

use anyhow::Context;
use thulla_server::{routes::AppState, serve, sounds, timers};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let sounds_path =
        std::env::var("SOUNDS_CONFIG").unwrap_or_else(|_| "config/sounds.json".into());
    let sounds = sounds::load(Path::new(&sounds_path))?;

    let port: u16 = match std::env::var("PORT") {
        Ok(p) => p.parse().with_context(|| format!("invalid PORT {p:?}"))?,
        Err(_) => 8080,
    };
    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .with_context(|| format!("binding port {port}"))?;
    tracing::info!(port, sounds = sounds.len(), "thulla-server listening");

    let state = AppState::new(sounds);
    timers::spawn_cleanup(state.rooms.clone());
    serve(listener, state).await?;
    Ok(())
}
