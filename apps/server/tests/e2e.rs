//! End-to-end: real HTTP + WebSocket server on a random port, four bots playing a full round.

use std::{
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use futures_util::{future::join_all, SinkExt, StreamExt};
use serde_json::{json, Value};
use thulla_server::{routes::AppState, serve, sounds};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};
use uuid::Uuid;

type Ws = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

const PLAY_CAP: usize = 2000;
const SOUND: &str = "fahhh";
const SOUNDS_CONFIG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/sounds.json");

async fn start_server() -> u16 {
    let sounds = sounds::load(Path::new(SOUNDS_CONFIG)).expect("sounds config");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        serve(listener, AppState::new(sounds)).await.unwrap();
    });
    port
}

async fn connect(port: u16) -> Ws {
    let (ws, _) = connect_async(format!("ws://127.0.0.1:{port}/ws"))
        .await
        .expect("websocket connect");
    ws
}

async fn send(ws: &mut Ws, msg: Value) {
    ws.send(Message::Text(msg.to_string())).await.unwrap();
}

async fn next_json(ws: &mut Ws) -> Value {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("timed out waiting for a server message")
            .expect("socket closed")
            .expect("socket error");
        if let Message::Text(text) = frame {
            return serde_json::from_str(&text).expect("server sent valid JSON");
        }
    }
}

/// Reads until a `room:state` satisfies `pred`.
async fn wait_for_state(ws: &mut Ws, pred: impl Fn(&Value) -> bool) -> Value {
    loop {
        let msg = next_json(ws).await;
        if msg["type"] == "room:state" && pred(&msg["payload"]) {
            return msg["payload"].clone();
        }
    }
}

struct Report {
    events: Vec<Value>,
    final_state: Value,
}

/// Plays the first legal card whenever it is this bot's turn, until the round ends.
async fn play_until_round_over(mut ws: Ws, my_id: String, plays: Arc<AtomicUsize>) -> Report {
    let mut my_turn = false;
    let mut events = Vec::new();
    let final_state;
    loop {
        let msg = next_json(&mut ws).await;
        match msg["type"].as_str().unwrap_or_default() {
            "room:state" => {
                let p = msg["payload"].clone();
                my_turn = p["turnPlayerId"] == json!(my_id);
                let over = matches!(p["status"].as_str(), Some("roundOver" | "gameOver"));
                if over {
                    final_state = p;
                    break;
                }
            }
            "trick:resolved" => events.push(msg["payload"].clone()),
            "hand:update" => {
                // The server sends room:state then hand:update on every change, so the
                // legal list here always matches the turn flag set just before it.
                if my_turn {
                    if let Some(card) = msg["payload"]["legal"].as_array().and_then(|l| l.first()) {
                        assert!(
                            plays.fetch_add(1, Ordering::SeqCst) < PLAY_CAP,
                            "exceeded {PLAY_CAP} plays"
                        );
                        send(
                            &mut ws,
                            json!({"type": "game:play", "payload": {"card": card, "soundId": SOUND}}),
                        )
                        .await;
                    }
                }
            }
            "error" => panic!("unexpected server error: {msg}"),
            _ => {}
        }
    }
    Report {
        events,
        final_state,
    }
}

#[tokio::test]
async fn rest_endpoints() {
    let port = start_server().await;
    let http = reqwest::Client::new();
    let base = format!("http://127.0.0.1:{port}");

    let health = http.get(format!("{base}/healthz")).send().await.unwrap();
    assert_eq!(health.status(), 200);
    assert_eq!(health.text().await.unwrap(), "ok");

    let created = http.post(format!("{base}/api/rooms")).send().await.unwrap();
    assert_eq!(created.status(), 201);
    let code = created.json::<Value>().await.unwrap()["code"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(code.len(), 6);

    let exists = http
        .get(format!("{base}/api/rooms/{code}"))
        .send()
        .await
        .unwrap();
    assert_eq!(exists.status(), 200);
    assert_eq!(
        exists.json::<Value>().await.unwrap(),
        json!({"exists": true, "playerCount": 0, "status": "lobby", "locked": false})
    );
    let missing = http
        .get(format!("{base}/api/rooms/NOPE00"))
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), 404);

    let sounds: Value = http
        .get(format!("{base}/api/sounds"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(sounds.as_array().unwrap().len(), 13);
    assert_eq!(sounds[0]["id"], SOUND);
}

#[tokio::test]
async fn four_bots_play_a_round() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let port = start_server().await;
        let http = reqwest::Client::new();
        let code = http
            .post(format!("http://127.0.0.1:{port}/api/rooms"))
            .send()
            .await
            .unwrap()
            .json::<Value>()
            .await
            .unwrap()["code"]
            .as_str()
            .unwrap()
            .to_string();

        // Join four bots; the first joiner is the host.
        let mut bots: Vec<(Ws, String)> = Vec::new();
        for i in 0..4 {
            let mut ws = connect(port).await;
            let guest_id = Uuid::new_v4().to_string();
            send(
                &mut ws,
                json!({"type": "room:join", "payload": {"code": code, "name": format!("Bot {i}"), "guestId": guest_id}}),
            )
            .await;
            bots.push((ws, guest_id));
        }
        // Public ids come from `you`; guest ids never appear in outbound messages.
        let mut public_ids = Vec::new();
        for (ws, _) in &mut bots {
            let state = wait_for_state(ws, |p| p["players"].as_array().map_or(0, Vec::len) == 4).await;
            public_ids.push(state["you"].as_str().unwrap().to_string());
        }

        // Host starts the game; every bot then plays until the round is over.
        let host_id = public_ids[0].clone();
        send(&mut bots[0].0, json!({"type": "game:start"})).await;
        let plays = Arc::new(AtomicUsize::new(0));
        let reports = join_all(bots.into_iter().zip(public_ids).map(|((ws, _), id)| {
            let plays = Arc::clone(&plays);
            tokio::spawn(async move { play_until_round_over(ws, id, plays).await })
        }))
        .await
        .into_iter()
        .map(|r| r.expect("bot task"))
        .collect::<Vec<_>>();

        let state = &reports[0].final_state;
        assert_eq!(state["status"], "roundOver", "round should end without a game over");
        assert_eq!(state["hostId"], json!(host_id));
        assert!(plays.load(Ordering::SeqCst) <= PLAY_CAP);
        // `you` is personalised per bot; everything else must match.
        let shared = |v: &Value| {
            let mut v = v.clone();
            v.as_object_mut().unwrap().remove("you");
            v
        };
        for r in &reports {
            assert_eq!(shared(&r.final_state), shared(state), "all bots see the same final state");
        }

        // Everyone got a view of the same events.
        let events = &reports[0].events;
        assert_eq!(events[0]["kind"], "firstTrick", "first trick comes first");
        assert_eq!(events[0]["soundId"], Value::Null);
        let mut thullas = 0;
        for ev in events {
            if ev["kind"] == "thulla" {
                thullas += 1;
                assert_eq!(ev["soundId"], SOUND, "thulla must echo the sound it was sent with");
                assert!(ev["fromPlayer"].is_string());
            } else {
                assert_eq!(ev["soundId"], Value::Null, "non-thulla trick carries no sound");
            }
        }
        println!("round finished after {} plays with {thullas} thulla(s)", plays.load(Ordering::SeqCst));

        // Penalties: 4 players finish 0,1,2,3 => 0+1+2+3 = 6, Bhabhi (last) pays 3.
        let last = &state["lastRound"];
        let finish: Vec<&str> = last["finishOrder"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(finish.len(), 4);
        let bhabhi = last["bhabhiId"].as_str().unwrap();
        assert_eq!(finish.last().copied(), Some(bhabhi), "Bhabhi finishes last");
        let penalties = last["penalties"].as_object().unwrap();
        assert_eq!(penalties.len(), 4);
        let sum: u64 = penalties.values().map(|v| v.as_u64().unwrap()).sum();
        assert_eq!(sum, 6);
        assert_eq!(penalties[bhabhi], 3);
        for p in state["players"].as_array().unwrap() {
            let id = p["id"].as_str().unwrap();
            assert_eq!(p["totalPenalty"], penalties[id], "totals match round penalties");
        }
    })
    .await
    .expect("test timed out");
}
