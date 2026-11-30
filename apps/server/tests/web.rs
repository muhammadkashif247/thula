//! Static site routing when `WEB_DIST` is set: SPA fallback, cache headers, API priority.

use std::{fs, path::Path, path::PathBuf};

use thulla_server::{routes::AppState, serve_with_web, sounds};
use tokio::net::TcpListener;

const SOUNDS_CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/sounds.json");

fn make_dist() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("thulla-web-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(dir.join("assets")).unwrap();
    fs::create_dir_all(dir.join("sounds")).unwrap();
    fs::write(dir.join("index.html"), "<!doctype html><title>app</title>").unwrap();
    fs::write(dir.join("assets/app-abc.js"), "console.log(1)").unwrap();
    fs::write(dir.join("sounds/fahhh.mp3"), [0u8; 16]).unwrap();
    dir
}

async fn start(dist: &Path) -> String {
    let sounds = sounds::load(Path::new(SOUNDS_CONFIG)).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let dist = dist.to_path_buf();
    tokio::spawn(async move {
        serve_with_web(listener, AppState::new(sounds), Some(&dist))
            .await
            .unwrap();
    });
    base
}

#[tokio::test]
async fn serves_app_with_spa_fallback_and_api_priority() {
    let dist = make_dist();
    let base = start(&dist).await;
    let c = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();

    // Index and SPA deep links: HTML, no-cache, 200.
    for path in ["/", "/index.html", "/r/ABC123"] {
        let r = c.get(format!("{base}{path}")).send().await.unwrap();
        assert_eq!(r.status(), 200, "{path}");
        assert_eq!(r.headers()["cache-control"], "no-cache", "{path}");
        assert!(r.text().await.unwrap().contains("<title>app</title>"));
    }

    // Hashed assets: immutable. Sounds: real file with audio type.
    let r = c
        .get(format!("{base}/assets/app-abc.js"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(
        r.headers()["cache-control"],
        "public, max-age=31536000, immutable"
    );
    let r = c
        .get(format!("{base}/sounds/fahhh.mp3"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "audio/mpeg");

    // Missing assets and unknown API paths are 404, never the SPA shell.
    assert_eq!(
        c.get(format!("{base}/assets/nope.js"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        c.get(format!("{base}/api/nope"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );

    // API routes keep priority.
    let r = c.get(format!("{base}/healthz")).send().await.unwrap();
    assert_eq!(r.text().await.unwrap(), "ok");
    let r = c.post(format!("{base}/api/rooms")).send().await.unwrap();
    assert_eq!(r.status(), 201);
    let r = c
        .get(format!("{base}/api/rooms/ZZZZZZ"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    assert!(r.headers()["content-type"]
        .to_str()
        .unwrap()
        .starts_with("application/json"));

    fs::remove_dir_all(&dist).ok();
}
