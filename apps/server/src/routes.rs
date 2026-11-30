//! HTTP routes and shared application state.

use std::{collections::HashMap, sync::Arc};

use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use thulla_protocol::{CreateRoomResponse, ErrorCode, ErrorPayload, RoomExistsResponse, SoundDef};
use tokio::sync::{Mutex, RwLock};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::{
    room::{self, Room},
    ws,
};

pub type Rooms = Arc<RwLock<HashMap<String, Arc<Mutex<Room>>>>>;

#[derive(Clone)]
pub struct AppState {
    pub rooms: Rooms,
    pub sounds: Arc<Vec<SoundDef>>,
}

impl AppState {
    pub fn new(sounds: Vec<SoundDef>) -> AppState {
        AppState {
            rooms: Arc::new(RwLock::new(HashMap::new())),
            sounds: Arc::new(sounds),
        }
    }

    /// Looks up a room. The map lock is released before the room lock is taken.
    pub async fn find_room(&self, code: &str) -> Option<Arc<Mutex<Room>>> {
        self.rooms.read().await.get(code).cloned()
    }
}

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/api/rooms", post(create_room))
        .route("/api/rooms/:code", get(get_room))
        .route("/api/sounds", get(list_sounds))
        .route("/ws", get(ws::ws_upgrade))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn create_room(State(state): State<AppState>) -> impl IntoResponse {
    let code = {
        let mut map = state.rooms.write().await;
        let code = loop {
            let candidate = room::generate_code();
            if !map.contains_key(&candidate) {
                break candidate;
            }
        };
        let room = Room::new(code.clone(), Arc::clone(&state.sounds));
        map.insert(code.clone(), Arc::new(Mutex::new(room)));
        code
    };
    tracing::info!(%code, "room created");
    (StatusCode::CREATED, Json(CreateRoomResponse { code }))
}

async fn get_room(State(state): State<AppState>, Path(code): Path<String>) -> Response {
    let code = code.trim().to_ascii_uppercase();
    match state.find_room(&code).await {
        Some(handle) => {
            let room = handle.lock().await;
            Json(RoomExistsResponse {
                exists: true,
                player_count: room.player_count(),
                status: room.status(),
            })
            .into_response()
        }
        None => (
            StatusCode::NOT_FOUND,
            Json(ErrorPayload::new(ErrorCode::RoomNotFound, "no such room")),
        )
            .into_response(),
    }
}

async fn list_sounds(State(state): State<AppState>) -> Json<Vec<SoundDef>> {
    Json(state.sounds.as_ref().clone())
}
