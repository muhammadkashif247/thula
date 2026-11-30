use std::path::Path;

use anyhow::Context;
use thulla_server::{routes::AppState, serve_with_web, sounds, web, Limits};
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
    // WEB_DIST: serve the built React app too (single-container deploy).
    let web_dist = match std::env::var("WEB_DIST") {
        Ok(dir) if !dir.is_empty() => Some(web::resolve_dist(&dir)?),
        _ => None,
    };

    let listener = TcpListener::bind(("0.0.0.0", port))
        .await
        .with_context(|| format!("binding port {port}"))?;
    tracing::info!(
        port,
        sounds = sounds.len(),
        web_dist = ?web_dist,
        "thulla-server listening"
    );

    // serve_with_web starts the room sweeper itself.
    let state = AppState::with_limits(sounds, Limits::from_env());
    serve_with_web(listener, state, web_dist.as_deref()).await?;
    Ok(())
}
