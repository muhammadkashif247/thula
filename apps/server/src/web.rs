//! Serves the built React app (`WEB_DIST`) alongside the API.
//!
//! Only used when `WEB_DIST` is set (production / single-container image).
//! Local dev leaves it unset and uses the Vite dev server instead.
//!
//! Routing rules:
//! - `/api/*`, `/ws`, `/healthz` are API routes and always win. Unknown `/api/*`
//!   paths return 404 instead of the SPA shell.
//! - `/assets/*` (content-hashed by Vite): long-lived immutable cache.
//! - Other real files (e.g. `/sounds/fahhh.mp3`) are served as-is.
//! - Anything else (e.g. `/r/ABC123`) returns `index.html` so the client router
//!   can handle it. HTML responses are `no-cache`.

use std::path::{Path, PathBuf};

use axum::{
    extract::Request,
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::Response,
    routing::any,
    Router,
};
use tower_http::services::{ServeDir, ServeFile};

const ASSET_CACHE: &str = "public, max-age=31536000, immutable";
const HTML_CACHE: &str = "no-cache";

/// Adds the static-site routes to `api`. API routes must already be on `api`;
/// anything it does not match falls through to the static site.
pub fn with_static_site(api: Router, dist: &Path) -> Router {
    let index = dist.join("index.html");

    // Requests under /api that no API route claims must stay 404, not index.html.
    let api = api
        .route("/api", any(not_found))
        .route("/api/*rest", any(not_found));

    let static_site = Router::new()
        .nest_service("/assets", ServeDir::new(dist.join("assets")))
        .fallback_service(
            ServeDir::new(dist)
                .append_index_html_on_directories(true)
                .fallback(ServeFile::new(index)),
        )
        .layer(middleware::from_fn(cache_headers));

    api.fallback_service(static_site)
}

async fn not_found() -> StatusCode {
    StatusCode::NOT_FOUND
}

async fn cache_headers(req: Request, next: Next) -> Response {
    let is_asset = req.uri().path().starts_with("/assets/");
    let mut res = next.run(req).await;
    if !res.status().is_success() {
        return res;
    }
    let is_html = res
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"text/html"));
    let value = if is_asset {
        ASSET_CACHE
    } else if is_html {
        HTML_CACHE
    } else {
        return res;
    };
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    res
}

/// Resolves `WEB_DIST` into a directory that must contain `index.html`.
pub fn resolve_dist(value: &str) -> anyhow::Result<PathBuf> {
    let dir = PathBuf::from(value);
    if !dir.join("index.html").is_file() {
        anyhow::bail!("WEB_DIST {} has no index.html", dir.display());
    }
    Ok(dir)
}
