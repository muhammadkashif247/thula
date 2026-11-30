//! HTTP routes and shared application state.

use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::{
    extract::{ConnectInfo, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use thulla_protocol::{CreateRoomResponse, ErrorCode, ErrorPayload, RoomExistsResponse, SoundDef};
use tokio::{
    sync::{Mutex, RwLock},
    time::Instant,
};
use tower_http::{cors::CorsLayer, trace::TraceLayer};

pub use crate::limits::Limits;
use crate::{
    room::{self, Room},
    ws,
};

pub type Rooms = Arc<RwLock<HashMap<String, Arc<Mutex<Room>>>>>;

/// Window for `rooms_per_ip_per_min`.
const RATE_WINDOW: Duration = Duration::from_secs(60);
/// Hard cap on tracked client IPs (memory bound for the rate-limit map).
const MAX_RATE_KEYS: usize = 10_000;

#[derive(Clone)]
pub struct AppState {
    pub rooms: Rooms,
    pub sounds: Arc<Vec<SoundDef>>,
    pub limits: Limits,
    /// guestId -> code of the one room that guest currently holds a seat in.
    /// Leaf lock: never held while awaiting a room mutex.
    pub registry: Arc<Mutex<HashMap<String, String>>>,
    /// Client IP -> recent `POST /api/rooms` times (rolling window).
    pub room_rate: Arc<Mutex<HashMap<IpAddr, VecDeque<Instant>>>>,
}

impl AppState {
    pub fn new(sounds: Vec<SoundDef>) -> AppState {
        AppState::with_limits(sounds, Limits::default())
    }

    pub fn with_limits(sounds: Vec<SoundDef>, limits: Limits) -> AppState {
        AppState {
            rooms: Arc::new(RwLock::new(HashMap::new())),
            sounds: Arc::new(sounds),
            limits,
            registry: Arc::new(Mutex::new(HashMap::new())),
            room_rate: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Looks up a room. The map lock is released before the room lock is taken.
    pub async fn find_room(&self, code: &str) -> Option<Arc<Mutex<Room>>> {
        self.rooms.read().await.get(code).cloned()
    }

    /// Forgets `guests`' registry entries, but only those still pointing at `code`.
    pub async fn unregister(&self, code: &str, guests: &[String]) {
        let mut reg = self.registry.lock().await;
        for guest in guests {
            if reg.get(guest).is_some_and(|c| c == code) {
                reg.remove(guest);
            }
        }
    }

    /// Deletes a room whose lock the caller already holds (`room` is that guard's target).
    /// Marks it `dead` first so a join already waiting on its mutex is refused.
    /// Lock order: room mutex, then rooms map, then registry. The map lock is never held
    /// while awaiting a room mutex.
    pub async fn drop_room(&self, code: &str, room: &mut Room) {
        room.dead = true;
        self.rooms.write().await.remove(code);
        self.unregister(code, &room.guest_ids()).await;
    }

    /// Spends one `POST /api/rooms` slot for `ip`; false when the window is full.
    /// A new key with the map full first prunes expired keys, then is refused if still full.
    async fn take_room_slot(&self, ip: IpAddr) -> bool {
        let now = Instant::now();
        let mut rate = self.room_rate.lock().await;
        if !rate.contains_key(&ip) && rate.len() >= MAX_RATE_KEYS {
            prune_rate_map(&mut rate, now);
            if rate.len() >= MAX_RATE_KEYS {
                return false;
            }
        }
        let slots = rate.entry(ip).or_default();
        prune_window(slots, now);
        if slots.len() >= self.limits.rooms_per_ip_per_min as usize {
            return false;
        }
        slots.push_back(now);
        true
    }
}

/// Drops rate-limit timestamps older than the rolling window.
pub fn prune_window(slots: &mut VecDeque<Instant>, now: Instant) {
    while slots.front().is_some_and(|t| now.duration_since(*t) >= RATE_WINDOW) {
        slots.pop_front();
    }
}

/// Prunes every IP's window and forgets IPs with no live timestamps.
pub fn prune_rate_map(rate: &mut HashMap<IpAddr, VecDeque<Instant>>, now: Instant) {
    rate.retain(|_, slots| {
        prune_window(slots, now);
        !slots.is_empty()
    });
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

/// Last `X-Forwarded-For` entry (the one our proxy appended) when it parses as an IP,
/// else the socket peer. Unknown peers share one bucket.
fn client_ip(headers: &HeaderMap, peer: Option<SocketAddr>) -> IpAddr {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').map(str::trim).find(|s| !s.is_empty()))
        .and_then(|s| s.parse::<IpAddr>().ok())
        .or_else(|| peer.map(|addr| addr.ip()))
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

fn error_response(status: StatusCode, code: ErrorCode, message: &str) -> Response {
    (status, Json(ErrorPayload::new(code, message))).into_response()
}

async fn create_room(
    State(state): State<AppState>,
    peer: Option<ConnectInfo<SocketAddr>>,
    headers: HeaderMap,
) -> Response {
    let ip = client_ip(&headers, peer.map(|ConnectInfo(addr)| addr));
    let code = {
        let mut map = state.rooms.write().await;
        // Room cap first: a refused create must not spend the client's per-IP slot.
        if map.len() >= state.limits.max_rooms {
            return error_response(
                StatusCode::SERVICE_UNAVAILABLE,
                ErrorCode::ServerFull,
                "Server is busy, try again soon",
            );
        }
        if !state.take_room_slot(ip).await {
            return error_response(
                StatusCode::TOO_MANY_REQUESTS,
                ErrorCode::RateLimited,
                "Too many rooms, try in a minute",
            );
        }
        let code = loop {
            let candidate = room::generate_code();
            if !map.contains_key(&candidate) {
                break candidate;
            }
        };
        let mut room = Room::new(code.clone(), Arc::clone(&state.sounds));
        room.left_autoplay = state.limits.left_autoplay;
        map.insert(code.clone(), Arc::new(Mutex::new(room)));
        code
    };
    tracing::info!(%code, "room created");
    (StatusCode::CREATED, Json(CreateRoomResponse { code })).into_response()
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
                locked: room.locked(),
            })
            .into_response()
        }
        None => error_response(StatusCode::NOT_FOUND, ErrorCode::RoomNotFound, "no such room"),
    }
}

async fn list_sounds(State(state): State<AppState>) -> Json<Vec<SoundDef>> {
    Json(state.sounds.as_ref().clone())
}
