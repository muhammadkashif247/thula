//! Room lifecycle, privacy and limits edge cases. Black-box: REST + websocket only, written from
//! the rooms contract. Test names match docs/EDGE_CASES.md.
//!
//! Import note: the contract puts `Limits` in `routes.rs` (or a new `limits.rs`). If
//! `routes::Limits` does not resolve, use `thulla_server::limits::Limits` instead.

use std::{path::Path, time::Duration};

use futures_util::{future::join_all, SinkExt, StreamExt};
use serde_json::{json, Value};
use thulla_server::{
    routes::{AppState, Limits},
    serve, sounds,
};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};
use uuid::Uuid;

type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

const SOUND: &str = "fahhh";
const EMOJI: &str = "😂";
const SOUNDS_CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/sounds.json");

// ---------- harness ----------

fn limits(idle_ms: u64, ghost_ms: u64) -> Limits {
    Limits {
        idle_ttl: Duration::from_millis(idle_ms),
        ghost_ttl: Duration::from_millis(ghost_ms),
        cleanup_every: Duration::from_millis(50),
        rooms_per_ip_per_min: 100,
        max_rooms: 1000,
        left_autoplay: Duration::from_millis(50),
    }
}

async fn start(limits: Limits) -> u16 {
    let sounds = sounds::load(Path::new(SOUNDS_CONFIG)).expect("sounds config");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        serve(listener, AppState::with_limits(sounds, limits)).await.unwrap();
    });
    port
}

async fn connect(port: u16) -> Ws {
    let (ws, _) = connect_async(format!("ws://127.0.0.1:{port}/ws")).await.expect("ws connect");
    ws
}

async fn send(ws: &mut Ws, msg: Value) {
    ws.send(Message::Text(msg.to_string())).await.unwrap();
}

async fn next_raw(ws: &mut Ws) -> String {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timed out waiting for a server message")
            .expect("socket closed")
            .expect("socket error");
        if let Message::Text(text) = frame {
            return text;
        }
    }
}

async fn next_json(ws: &mut Ws) -> Value {
    serde_json::from_str(&next_raw(ws).await).expect("server sent valid JSON")
}

/// Reads until a message of `kind` arrives; returns its payload.
async fn next_of(ws: &mut Ws, kind: &str) -> Value {
    loop {
        let msg = next_json(ws).await;
        if msg["type"] == kind {
            return msg["payload"].clone();
        }
    }
}

/// Reads until a `room:state` satisfies `pred`; returns its payload.
async fn wait_state(ws: &mut Ws, pred: impl Fn(&Value) -> bool) -> Value {
    loop {
        let msg = next_json(ws).await;
        if msg["type"] == "room:state" && pred(&msg["payload"]) {
            return msg["payload"].clone();
        }
    }
}

/// Reads until an `error` arrives; asserts its code; returns the payload.
async fn expect_error(ws: &mut Ws, code: &str) -> Value {
    let payload = next_of(ws, "error").await;
    assert_eq!(payload["code"], code, "unexpected error payload: {payload}");
    payload
}

/// Reads until any `error` arrives (code not pinned by the contract).
async fn expect_any_error(ws: &mut Ws) -> Value {
    next_of(ws, "error").await
}

/// Collects every raw frame received during `dur`.
async fn watch_for(ws: &mut Ws, dur: Duration) -> Vec<String> {
    let mut out = Vec::new();
    let deadline = tokio::time::Instant::now() + dur;
    while let Ok(frame) = tokio::time::timeout_at(deadline, ws.next()).await {
        match frame {
            Some(Ok(Message::Text(text))) => out.push(text),
            Some(Ok(_)) => {}
            _ => break,
        }
    }
    out
}

async fn join(ws: &mut Ws, code: &str, name: &str, guest: &str) -> Value {
    send(ws, json!({"type": "room:join", "payload": {"code": code, "name": name, "guestId": guest}})).await;
    wait_state(ws, |p| names(p).contains(&name.to_string())).await
}

fn names(state: &Value) -> Vec<String> {
    state["players"]
        .as_array()
        .map(|a| a.iter().map(|p| p["name"].as_str().unwrap_or_default().to_string()).collect())
        .unwrap_or_default()
}

/// Public playerId of the seat called `name`, read from a room:state.
fn id_of(state: &Value, name: &str) -> String {
    state["players"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .unwrap_or_else(|| panic!("no seat named {name} in {state}"))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn player_count(state: &Value) -> usize {
    state["players"].as_array().map_or(0, Vec::len)
}

async fn post_room(port: u16, xff: Option<&str>) -> reqwest::Response {
    let mut req = reqwest::Client::new().post(format!("http://127.0.0.1:{port}/api/rooms"));
    if let Some(v) = xff {
        req = req.header("X-Forwarded-For", v);
    }
    req.send().await.unwrap()
}

async fn create_room(port: u16) -> String {
    let resp = post_room(port, None).await;
    assert_eq!(resp.status(), 201);
    resp.json::<Value>().await.unwrap()["code"].as_str().unwrap().to_string()
}

/// GET /api/rooms/:code. None when the room is gone (404).
async fn room_info(port: u16, code: &str) -> Option<Value> {
    let resp = reqwest::get(format!("http://127.0.0.1:{port}/api/rooms/{code}")).await.unwrap();
    if resp.status() == 404 {
        return None;
    }
    assert_eq!(resp.status(), 200);
    Some(resp.json().await.unwrap())
}

/// Polls until the room is gone, up to `max_ms`. Returns whether it was deleted.
async fn wait_gone(port: u16, code: &str, max_ms: u64) -> bool {
    let deadline = tokio::time::Instant::now() + Duration::from_millis(max_ms);
    while tokio::time::Instant::now() < deadline {
        if room_info(port, code).await.is_none() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    room_info(port, code).await.is_none()
}

async fn sleep_ms(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

struct Seat {
    ws: Ws,
    guest: String,
    name: String,
}

fn new_guest() -> String {
    Uuid::new_v4().to_string()
}

/// Joins three named seats (host first) and waits until everyone sees three players.
async fn seat_three(port: u16, code: &str) -> Vec<Seat> {
    let mut seats = Vec::new();
    for name in ["Asha", "Bilal", "Chen"] {
        let mut ws = connect(port).await;
        let guest = new_guest();
        join(&mut ws, code, name, &guest).await;
        seats.push(Seat { ws, guest, name: name.to_string() });
    }
    // The last joiner already received the three-player state from its own join.
    let n = seats.len();
    for s in seats[..n - 1].iter_mut() {
        wait_state(&mut s.ws, |p| player_count(p) == 3).await;
    }
    seats
}

async fn start_game(ws: &mut Ws) {
    send(ws, json!({"type": "game:start"})).await;
}

/// One bot's recording: every raw frame it received, and the last room:state it saw.
struct Run {
    frames: Vec<String>,
    state: Value,
}

/// Plays the first legal card whenever it is this socket's turn, until the round or game ends.
async fn drive(mut ws: Ws) -> Run {
    let mut frames = Vec::new();
    let mut my_turn = false;
    let mut state;
    loop {
        let raw = next_raw(&mut ws).await;
        frames.push(raw.clone());
        let msg: Value = serde_json::from_str(&raw).unwrap();
        match msg["type"].as_str() {
            Some("room:state") => {
                let p = msg["payload"].clone();
                my_turn = p["turnPlayerId"].is_string() && p["turnPlayerId"] == p["you"];
                let over = matches!(p["status"].as_str(), Some("roundOver" | "gameOver"));
                state = p;
                if over {
                    break;
                }
            }
            Some("hand:update") if my_turn => {
                if let Some(card) = msg["payload"]["legal"].get(0) {
                    send(&mut ws, json!({"type": "game:play", "payload": {"card": card, "soundId": SOUND}})).await;
                }
            }
            _ => {}
        }
    }
    Run { frames, state }
}

/// Drives every given socket to the end of the round. Panics after 20 s.
async fn play_to_end(sockets: Vec<Ws>) -> Vec<Run> {
    tokio::time::timeout(Duration::from_secs(20), async {
        join_all(sockets.into_iter().map(|ws| tokio::spawn(drive(ws))))
            .await
            .into_iter()
            .map(|r| r.expect("bot task"))
            .collect()
    })
    .await
    .expect("round did not finish")
}

/// True if some room:state in `frames` lists `name` with left == true.
fn saw_left(frames: &[String], name: &str) -> bool {
    frames.iter().any(|raw| {
        let msg: Value = serde_json::from_str(raw).unwrap();
        msg["type"] == "room:state"
            && msg["payload"]["players"]
                .as_array()
                .map_or(false, |ps| ps.iter().any(|p| p["name"] == name && p["left"] == true))
    })
}

/// Creates a 3-seat game, starts it, and returns the seats (not yet driven).
async fn started_three(port: u16) -> (String, Vec<Seat>) {
    let code = create_room(port).await;
    let mut seats = seat_three(port, &code).await;
    start_game(&mut seats[0].ws).await;
    (code, seats)
}

// ---------- E1-E6: idle cleanup ----------

#[tokio::test(flavor = "multi_thread")]
async fn e01_never_joined_room_deleted_after_idle() {
    let port = start(limits(400, 5000)).await;
    let code = create_room(port).await;
    sleep_ms(100).await;
    assert!(room_info(port, &code).await.is_some(), "alive before idle_ttl");
    assert!(wait_gone(port, &code, 1500).await, "deleted after idle_ttl");
}

#[tokio::test(flavor = "multi_thread")]
async fn e02_creator_disconnect_deletes_room_after_idle() {
    let port = start(limits(500, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    drop(host);
    sleep_ms(250).await;
    assert!(room_info(port, &code).await.is_some(), "alive shortly after disconnect");
    assert!(wait_gone(port, &code, 1500).await, "deleted idle_ttl after disconnect");
}

#[tokio::test(flavor = "multi_thread")]
async fn e03_connected_player_keeps_room_alive() {
    let port = start(limits(300, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    sleep_ms(900).await;
    let info = room_info(port, &code).await.expect("room still alive");
    assert_eq!(info["playerCount"], 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn e04_reconnect_before_idle_resets_clock() {
    let port = start(limits(600, 5000)).await;
    let code = create_room(port).await;
    let guest = new_guest();
    let mut ws = connect(port).await;
    join(&mut ws, &code, "Dee", &guest).await;
    drop(ws); // t0: nobody connected
    sleep_ms(400).await;
    let mut ws = connect(port).await;
    join(&mut ws, &code, "Dee", &guest).await; // reconnect at t0+400
    sleep_ms(50).await;
    drop(ws); // idle clock restarts at ~t0+450
    sleep_ms(400).await; // ~t0+850: past the original t0+600 deadline
    assert!(room_info(port, &code).await.is_some(), "clock was reset by the reconnect");
    assert!(wait_gone(port, &code, 1500).await, "deleted idle_ttl after the second disconnect");
}

#[tokio::test(flavor = "multi_thread")]
async fn e05_finished_game_everyone_gone_deleted() {
    let port = start(limits(400, 5000)).await;
    let (code, mut seats) = started_three(port).await;
    // Chen leaves mid-game; the round ends with two seats, which is a game over (see E18).
    send(&mut seats[2].ws, json!({"type": "room:leave"})).await;
    next_of(&mut seats[2].ws, "room:left").await;
    let chen_ws = seats.pop().unwrap().ws;
    drop(chen_ws);
    let remaining: Vec<Ws> = seats.into_iter().map(|s| s.ws).collect();
    let runs = play_to_end(remaining).await;
    assert_eq!(runs[0].state["status"], "gameOver");
    // Everyone is gone now (the bots dropped their sockets when the run ended).
    assert!(wait_gone(port, &code, 2000).await, "finished room deleted once empty");
}

#[tokio::test(flavor = "multi_thread")]
async fn e06_deleted_room_is_404_and_join_not_found() {
    let port = start(limits(300, 5000)).await;
    let code = create_room(port).await;
    assert!(wait_gone(port, &code, 1500).await);
    let resp = reqwest::get(format!("http://127.0.0.1:{port}/api/rooms/{code}")).await.unwrap();
    assert_eq!(resp.status(), 404);
    let mut ws = connect(port).await;
    join_expect_error(&mut ws, &code, "Late", &new_guest(), "ROOM_NOT_FOUND").await;
}

async fn join_expect_error(ws: &mut Ws, code: &str, name: &str, guest: &str, err: &str) {
    send(ws, json!({"type": "room:join", "payload": {"code": code, "name": name, "guestId": guest}})).await;
    expect_error(ws, err).await;
}

// ---------- E7-E10: one room per player ----------

#[tokio::test(flavor = "multi_thread")]
async fn e07_joining_room_b_removes_player_from_lobby_a() {
    let port = start(limits(5000, 5000)).await;
    let code_a = create_room(port).await;
    let code_b = create_room(port).await;
    let mut host_a = connect(port).await;
    join(&mut host_a, &code_a, "Host", &new_guest()).await;
    let mut pat = connect(port).await;
    let pat_guest = new_guest();
    join(&mut pat, &code_a, "Pat", &pat_guest).await;
    wait_state(&mut host_a, |p| player_count(p) == 2).await;

    let mut pat_b = connect(port).await;
    join(&mut pat_b, &code_b, "Pat", &pat_guest).await;
    let in_a = wait_state(&mut host_a, |p| !names(p).contains(&"Pat".to_string())).await;
    assert_eq!(player_count(&in_a), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn e08a_host_moving_to_room_b_passes_host_in_a() {
    let port = start(limits(5000, 5000)).await;
    let code_a = create_room(port).await;
    let code_b = create_room(port).await;
    let mut host = connect(port).await;
    let host_guest = new_guest();
    join(&mut host, &code_a, "Host", &host_guest).await;
    let mut p1 = connect(port).await;
    join(&mut p1, &code_a, "Pia", &new_guest()).await;
    let mut p2 = connect(port).await;
    join(&mut p2, &code_a, "Qais", &new_guest()).await;
    let state = wait_state(&mut p1, |p| player_count(p) == 3).await;
    let host_id = id_of(&state, "Host");
    assert_eq!(state["hostId"], json!(host_id));

    let mut host_b = connect(port).await;
    join(&mut host_b, &code_b, "Host", &host_guest).await;
    let after = wait_state(&mut p1, |p| names(p).len() == 2).await;
    assert_eq!(after["hostId"], json!(id_of(&after, "Pia")), "host passes to the next player");
}

#[tokio::test(flavor = "multi_thread")]
async fn e08b_emptied_room_a_deleted_when_host_moves() {
    let port = start(limits(5000, 5000)).await;
    let code_a = create_room(port).await;
    let code_b = create_room(port).await;
    let mut host = connect(port).await;
    let host_guest = new_guest();
    join(&mut host, &code_a, "Host", &host_guest).await;
    let mut host_b = connect(port).await;
    join(&mut host_b, &code_b, "Host", &host_guest).await;
    assert!(wait_gone(port, &code_a, 1000).await, "A is deleted once it is empty");
}

#[tokio::test(flavor = "multi_thread")]
async fn e09_mid_game_move_marks_left_then_removed_at_round_end() {
    let port = start(limits(5000, 5000)).await;
    let (_code_a, mut seats) = started_three(port).await;
    let code_b = create_room(port).await;
    // Chen moves to room B while A is playing. Chen is not driven, so A cannot finish
    // before the move; the old socket then drops.
    let chen = seats.pop().unwrap();
    let mut chen_b = connect(port).await;
    join(&mut chen_b, &code_b, &chen.name, &chen.guest).await;
    drop(chen.ws);
    let runs = play_to_end(seats.into_iter().map(|s| s.ws).collect()).await;
    assert!(saw_left(&runs[0].frames, "Chen"), "Chen shown as left mid-round");
    assert!(!names(&runs[0].state).contains(&"Chen".to_string()), "removed at round end");
}

#[tokio::test(flavor = "multi_thread")]
async fn e10a_rejoining_old_lobby_is_a_fresh_join() {
    let port = start(limits(5000, 5000)).await;
    let code_a = create_room(port).await;
    let code_b = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code_a, "Host", &new_guest()).await;
    let mut pat = connect(port).await;
    let pat_guest = new_guest();
    join(&mut pat, &code_a, "Pat", &pat_guest).await;
    let mut pat_b = connect(port).await;
    join(&mut pat_b, &code_b, "Pat", &pat_guest).await;
    let mut pat_again = connect(port).await;
    let back = join(&mut pat_again, &code_a, "Pat", &pat_guest).await;
    assert_eq!(player_count(&back), 2, "lobby A accepts the fresh join");
}

#[tokio::test(flavor = "multi_thread")]
async fn e10b_moved_player_refused_while_old_room_plays() {
    let port = start(limits(5000, 5000)).await;
    let (code_a, mut seats) = started_three(port).await;
    let code_b = create_room(port).await;
    // Chen leaves A mid-game and joins B.
    let chen = seats.pop().unwrap();
    let mut chen_b = connect(port).await;
    join(&mut chen_b, &code_b, &chen.name, &chen.guest).await;
    drop(chen.ws);
    let mut newcomer = connect(port).await;
    join_expect_error(&mut newcomer, &code_a, "Late", &new_guest(), "GAME_IN_PROGRESS").await;
    let _ = seats; // undriven seats are dropped with the test
}

// ---------- E11-E13: privacy ----------

#[tokio::test(flavor = "multi_thread")]
async fn e11_no_guest_id_in_any_frame() {
    let port = start(limits(5000, 5000)).await;
    let (code, mut seats) = started_three(port).await;
    let guests: Vec<String> = seats.iter().map(|s| s.guest.clone()).collect();

    // Chat, emoji and sound during the game (sent before the bots start driving).
    send(&mut seats[1].ws, json!({"type": "chat:send", "payload": {"text": "hello"}})).await;
    send(&mut seats[1].ws, json!({"type": "emoji:send", "payload": {"emoji": EMOJI}})).await;
    send(&mut seats[1].ws, json!({"type": "sound:play", "payload": {"soundId": SOUND}})).await;
    // A rejected join with a blank name, on a socket that stays silent otherwise.
    let mut bad = connect(port).await;
    send(&mut bad, json!({"type": "room:join", "payload": {"code": code, "name": "", "guestId": guests[0]}})).await;
    let mut bad_frames = vec![next_raw(&mut bad).await];

    let sockets: Vec<Ws> = seats.into_iter().map(|s| s.ws).collect();
    let runs = play_to_end(sockets).await;
    bad_frames.extend(watch_for(&mut bad, Duration::from_millis(100)).await);

    let mut all: Vec<String> = bad_frames;
    for r in &runs {
        all.extend(r.frames.iter().cloned());
    }
    assert!(all.iter().any(|f| f.contains("trick:resolved")), "game produced trick events");
    assert!(all.iter().any(|f| f.contains("chat:message")), "chat was broadcast");
    for f in &all {
        for g in &guests {
            assert!(!f.contains(g.as_str()), "guestId leaked in frame: {f}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn e12_other_players_public_id_as_guest_creates_new_seat() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    let host_state = join(&mut host, &code, "Host", &new_guest()).await;
    let host_public = id_of(&host_state, "Host");

    let mut intruder = connect(port).await;
    let state = join(&mut intruder, &code, "Intruder", &host_public).await;
    assert_eq!(player_count(&state), 2, "a new seat was created");
    assert_ne!(state["you"], json!(host_public));
    let host_view = wait_state(&mut host, |p| player_count(p) == 2).await;
    assert_eq!(id_of(&host_view, "Host"), host_public, "host keeps its seat");
}

#[tokio::test(flavor = "multi_thread")]
async fn e13_rest_room_view_has_only_four_fields() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let info = room_info(port, &code).await.unwrap();
    let mut keys: Vec<&str> = info.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, vec!["exists", "locked", "playerCount", "status"]);
    assert_eq!(info["playerCount"], 1);
    assert_eq!(info["status"], "lobby");
}

// ---------- E14-E19: leave ----------

#[tokio::test(flavor = "multi_thread")]
async fn e14_lobby_leave_removes_seat_and_confirms_to_leaver() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut seats = seat_three(port, &code).await;
    send(&mut seats[2].ws, json!({"type": "room:leave"})).await;
    next_of(&mut seats[2].ws, "room:left").await;
    let state = wait_state(&mut seats[0].ws, |p| player_count(p) == 2).await;
    assert!(!names(&state).contains(&"Chen".to_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn e15_last_player_leaving_deletes_room() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    send(&mut host, json!({"type": "room:leave"})).await;
    next_of(&mut host, "room:left").await;
    assert!(wait_gone(port, &code, 1000).await, "empty room is deleted");
}

#[tokio::test(flavor = "multi_thread")]
async fn e16_host_leaving_passes_host_to_first_connected() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut seats = seat_three(port, &code).await;
    send(&mut seats[0].ws, json!({"type": "room:leave"})).await;
    next_of(&mut seats[0].ws, "room:left").await;
    let state = wait_state(&mut seats[1].ws, |p| player_count(p) == 2).await;
    assert_eq!(state["hostId"], json!(id_of(&state, "Bilal")));
    assert_eq!(state["you"], json!(id_of(&state, "Bilal")));
}

#[tokio::test(flavor = "multi_thread")]
async fn e17_mid_game_leave_autoplays_and_removes_seat_after_round() {
    let port = start(limits(5000, 5000)).await;
    let (_code, mut seats) = started_three(port).await;
    send(&mut seats[2].ws, json!({"type": "room:leave"})).await;
    next_of(&mut seats[2].ws, "room:left").await;
    let chen_ws = seats.pop().unwrap().ws;
    drop(chen_ws);
    let runs = play_to_end(seats.into_iter().map(|s| s.ws).collect()).await;
    assert!(saw_left(&runs[0].frames, "Chen"), "Chen shown as left during the round");
    let names_end = names(&runs[0].state);
    assert!(!names_end.contains(&"Chen".to_string()), "left seat removed at round end");
    assert_eq!(runs[0].state["status"], "gameOver", "two seats left is a game over (E18)");
}

#[tokio::test(flavor = "multi_thread")]
async fn e18_leave_mid_game_below_three_is_game_over() {
    let port = start(limits(5000, 5000)).await;
    let (_code, mut seats) = started_three(port).await;
    send(&mut seats[1].ws, json!({"type": "room:leave"})).await;
    next_of(&mut seats[1].ws, "room:left").await;
    let bilal = seats.remove(1).ws;
    drop(bilal);
    let runs = play_to_end(seats.into_iter().map(|s| s.ws).collect()).await;
    let state = &runs[0].state;
    assert_eq!(state["status"], "gameOver");
    let winner = state["winnerId"].as_str().expect("winner set");
    assert!(state["players"].as_array().unwrap().iter().any(|p| p["id"] == json!(winner)));
}

#[tokio::test(flavor = "multi_thread")]
async fn e19_leave_without_room_is_bad_request() {
    let port = start(limits(5000, 5000)).await;
    let mut ws = connect(port).await;
    send(&mut ws, json!({"type": "room:leave"})).await;
    expect_error(&mut ws, "BAD_REQUEST").await;
}

// ---------- E20-E22: ghost seats ----------

#[tokio::test(flavor = "multi_thread")]
async fn e20a_lobby_ghost_removed_after_ghost_ttl() {
    let port = start(limits(5000, 300)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let mut ghost = connect(port).await;
    join(&mut ghost, &code, "Ghost", &new_guest()).await;
    wait_state(&mut host, |p| player_count(p) == 2).await;
    drop(ghost);
    wait_state(&mut host, |p| player_count(p) == 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn e20b_reconnect_before_ghost_ttl_keeps_seat() {
    let port = start(limits(5000, 800)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let guest = new_guest();
    let mut ghost = connect(port).await;
    let joined = join(&mut ghost, &code, "Ghost", &guest).await;
    let seat_id = id_of(&joined, "Ghost");
    drop(ghost);
    sleep_ms(200).await;
    let mut back = connect(port).await;
    let rejoined = join(&mut back, &code, "Ghost", &guest).await;
    assert_eq!(id_of(&rejoined, "Ghost"), seat_id, "same seat after reconnect");
    for raw in watch_for(&mut host, Duration::from_millis(1200)).await {
        let msg: Value = serde_json::from_str(&raw).unwrap();
        if msg["type"] == "room:state" {
            assert!(names(&msg["payload"]).contains(&"Ghost".to_string()), "seat was removed: {raw}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn e21_disconnected_seat_kept_while_playing() {
    let port = start(limits(5000, 200)).await;
    let (code, mut seats) = started_three(port).await;
    let chen = seats.pop().unwrap();
    let st = wait_state(&mut seats[0].ws, |p| p["status"] == "playing").await;
    let chen_id = id_of(&st, "Chen");
    drop(chen.ws);
    // Well past ghost_ttl: the seat must still be there while the game runs.
    for raw in watch_for(&mut seats[0].ws, Duration::from_millis(600)).await {
        let msg: Value = serde_json::from_str(&raw).unwrap();
        if msg["type"] == "room:state" {
            assert!(names(&msg["payload"]).contains(&"Chen".to_string()), "playing seat removed: {raw}");
        }
    }
    let mut back = connect(port).await;
    let rejoined = join(&mut back, &code, "Chen", &chen.guest).await;
    assert_eq!(id_of(&rejoined, "Chen"), chen_id, "same seat after reconnect");
}

#[tokio::test(flavor = "multi_thread")]
async fn e22_ghost_removal_frees_slot_in_full_room() {
    let port = start(limits(5000, 300)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let mut others = Vec::new();
    for i in 1..10 {
        let mut ws = connect(port).await;
        join(&mut ws, &code, &format!("P{i}"), &new_guest()).await;
        others.push(ws);
    }
    wait_state(&mut host, |p| player_count(p) == 10).await;
    let mut eleventh = connect(port).await;
    join_expect_error(&mut eleventh, &code, "Eleventh", &new_guest(), "ROOM_FULL").await;

    drop(others.remove(4)); // P5 disconnects
    wait_state(&mut host, |p| player_count(p) == 9).await;
    let mut late = connect(port).await;
    join(&mut late, &code, "Late", &new_guest()).await;
    wait_state(&mut host, |p| player_count(p) == 10).await;
}

// ---------- E23-E26: kick and lock ----------

#[tokio::test(flavor = "multi_thread")]
async fn e23_kicked_player_rejoin_refused_other_rooms_fine() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let kicked_guest = new_guest();
    let mut kicked = connect(port).await;
    let k_state = join(&mut kicked, &code, "Kay", &kicked_guest).await;
    let kay_id = id_of(&k_state, "Kay");
    send(&mut host, json!({"type": "room:kick", "payload": {"playerId": kay_id}})).await;
    expect_error(&mut kicked, "KICKED").await;

    let mut again = connect(port).await;
    join_expect_error(&mut again, &code, "Kay", &kicked_guest, "KICKED").await;

    let other = create_room(port).await;
    let mut elsewhere = connect(port).await;
    let ok = join(&mut elsewhere, &other, "Kay", &kicked_guest).await;
    assert_eq!(player_count(&ok), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn e24_kicked_socket_gets_no_other_tab() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let kicked_guest = new_guest();
    let mut kicked = connect(port).await;
    let k_state = join(&mut kicked, &code, "Kay", &kicked_guest).await;
    send(&mut host, json!({"type": "room:kick", "payload": {"playerId": id_of(&k_state, "Kay")}})).await;
    expect_error(&mut kicked, "KICKED").await;

    let mut again = connect(port).await;
    join_expect_error(&mut again, &code, "Kay", &kicked_guest, "KICKED").await;
    for frame in watch_for(&mut kicked, Duration::from_millis(500)).await {
        assert!(!frame.contains("OTHER_TAB"), "kicked socket got OTHER_TAB: {frame}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn e25_lock_blocks_new_joins_not_seated_players() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let pat_guest = new_guest();
    let mut pat = connect(port).await;
    join(&mut pat, &code, "Pat", &pat_guest).await;

    send(&mut host, json!({"type": "room:lock", "payload": {"locked": true}})).await;
    wait_state(&mut host, |p| p["locked"] == true).await;
    assert_eq!(room_info(port, &code).await.unwrap()["locked"], true);

    let mut outsider = connect(port).await;
    join_expect_error(&mut outsider, &code, "Outsider", &new_guest(), "ROOM_LOCKED").await;

    drop(pat);
    let mut pat_back = connect(port).await;
    join(&mut pat_back, &code, "Pat", &pat_guest).await; // seated players can always reconnect

    send(&mut host, json!({"type": "room:lock", "payload": {"locked": false}})).await;
    wait_state(&mut host, |p| p["locked"] == false).await;
    let mut outsider2 = connect(port).await;
    let ok = join(&mut outsider2, &code, "Outsider", &new_guest()).await;
    assert_eq!(player_count(&ok), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn e26_non_host_cannot_lock() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut host = connect(port).await;
    join(&mut host, &code, "Host", &new_guest()).await;
    let mut pat = connect(port).await;
    join(&mut pat, &code, "Pat", &new_guest()).await;
    send(&mut pat, json!({"type": "room:lock", "payload": {"locked": true}})).await;
    expect_error(&mut pat, "NOT_HOST").await;
    assert_eq!(room_info(port, &code).await.unwrap()["locked"], false);
}

// ---------- E27-E28: REST limits ----------

#[tokio::test(flavor = "multi_thread")]
async fn e27_rate_limit_per_ip_uses_last_forwarded_entry() {
    let mut lim = limits(5000, 5000);
    lim.rooms_per_ip_per_min = 5;
    let port = start(lim).await;
    for _ in 0..5 {
        assert_eq!(post_room(port, Some("10.0.0.1")).await.status(), 201);
    }
    let resp = post_room(port, Some("10.0.0.1")).await;
    assert_eq!(resp.status(), 429);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "RATE_LIMITED");
    assert!(body["message"].is_string());
    // Last X-Forwarded-For entry is the client IP, so a spoofed first entry changes nothing.
    assert_eq!(post_room(port, Some("203.0.113.9, 10.0.0.1")).await.status(), 429);
    assert_eq!(post_room(port, Some("10.0.0.2")).await.status(), 201, "other IP unaffected");
}

#[tokio::test(flavor = "multi_thread")]
async fn e28_global_cap_returns_server_full() {
    let mut lim = limits(5000, 5000);
    lim.max_rooms = 2;
    let port = start(lim).await;
    assert_eq!(post_room(port, None).await.status(), 201);
    assert_eq!(post_room(port, None).await.status(), 201);
    let resp = post_room(port, None).await;
    assert_eq!(resp.status(), 503);
    let body: Value = resp.json().await.unwrap();
    assert_eq!(body["code"], "SERVER_FULL");
    assert!(body["message"].is_string());
}

// ---------- E29-E32: identity, codes, names, in-game joins ----------

#[tokio::test(flavor = "multi_thread")]
async fn e29_same_guest_second_connection_takes_seat_old_gets_other_tab() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let guest = new_guest();
    let mut first = connect(port).await;
    join(&mut first, &code, "Dee", &guest).await;
    let mut second = connect(port).await;
    let state = join(&mut second, &code, "Dee", &guest).await;
    assert_eq!(player_count(&state), 1, "no duplicate seat");
    expect_error(&mut first, "OTHER_TAB").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn e30_room_code_case_insensitive_and_trimmed() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let lower = code.to_lowercase();
    let info = reqwest::get(format!("http://127.0.0.1:{port}/api/rooms/{lower}")).await.unwrap();
    assert_eq!(info.status(), 200, "lower-case lookup");
    let spaced = reqwest::get(format!("http://127.0.0.1:{port}/api/rooms/%20{lower}%20")).await.unwrap();
    assert_eq!(spaced.status(), 200, "padded lookup");
    let mut ws = connect(port).await;
    let state = join(&mut ws, &format!("  {lower} "), "Case", &new_guest()).await;
    assert_eq!(player_count(&state), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn e31_bad_names_rejected() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut ws = connect(port).await;
    join_expect_error(&mut ws, &code, "", &new_guest(), "BAD_NAME").await;
    join_expect_error(&mut ws, &code, "abcdefghijklmnopq", &new_guest(), "BAD_NAME").await;
    // The same socket can still join with a valid name afterwards.
    let state = join(&mut ws, &code, "abcdefghijklmnop", &new_guest()).await;
    assert_eq!(player_count(&state), 1, "16-character name is accepted");
}

#[tokio::test(flavor = "multi_thread")]
async fn e32a_new_guest_refused_while_playing() {
    let port = start(limits(5000, 5000)).await;
    let (code, seats) = started_three(port).await;
    let mut late = connect(port).await;
    join_expect_error(&mut late, &code, "Late", &new_guest(), "GAME_IN_PROGRESS").await;
    drop(seats);
}

#[tokio::test(flavor = "multi_thread")]
async fn e32b_new_guest_may_join_during_round_over() {
    let port = start(limits(5000, 5000)).await;
    let (code, seats) = started_three(port).await;
    let runs = play_to_end(seats.into_iter().map(|s| s.ws).collect()).await;
    assert_eq!(runs[0].state["status"], "roundOver");
    let mut late = connect(port).await;
    let state = join(&mut late, &code, "Late", &new_guest()).await;
    assert!(names(&state).contains(&"Late".to_string()));
}

// ---------- E33 and extras ----------

#[tokio::test(flavor = "multi_thread")]
async fn e33_everyone_disconnects_mid_game_deleted_after_idle() {
    let port = start(limits(500, 5000)).await;
    let (code, seats) = started_three(port).await;
    drop(seats);
    sleep_ms(150).await;
    assert!(room_info(port, &code).await.is_some(), "alive right after everyone left");
    assert!(wait_gone(port, &code, 1500).await, "deleted after idle_ttl");
}

#[tokio::test(flavor = "multi_thread")]
async fn x01_kick_during_playing_is_rejected() {
    let port = start(limits(5000, 5000)).await;
    let (_code, mut seats) = started_three(port).await;
    let st = wait_state(&mut seats[0].ws, |p| p["status"] == "playing").await;
    let bilal = id_of(&st, "Bilal");
    send(&mut seats[0].ws, json!({"type": "room:kick", "payload": {"playerId": bilal}})).await;
    expect_error(&mut seats[0].ws, "GAME_IN_PROGRESS").await;
    // Bilal was not removed: no KICKED reached Bilal's socket.
    for frame in watch_for(&mut seats[1].ws, Duration::from_millis(300)).await {
        assert!(!frame.contains("KICKED"), "kick took effect during play: {frame}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn x02_malformed_and_unknown_messages_keep_socket_alive() {
    let port = start(limits(5000, 5000)).await;
    let code = create_room(port).await;
    let mut ws = connect(port).await;
    ws.send(Message::Text("not json".into())).await.unwrap();
    ws.send(Message::Text(json!({"type": "no:such:thing"}).to_string())).await.unwrap();
    expect_any_error(&mut ws).await;
    expect_any_error(&mut ws).await;
    let state = join(&mut ws, &code, "Still", &new_guest()).await;
    assert_eq!(player_count(&state), 1);
}
