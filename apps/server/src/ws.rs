//! WebSocket connection handling (`/ws`).

use std::{sync::Arc, time::Duration};

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
};
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use thulla_protocol::{ClientMessage, ErrorCode, ErrorPayload, RoomJoin, ServerMessage};
use tokio::sync::{mpsc, Mutex};
use uuid::Uuid;

use crate::{
    room::{self, Room},
    routes::AppState,
    timers,
};

/// No inbound frame (the client pings every 20 s) for this long means the peer is gone.
const READ_IDLE: Duration = Duration::from_secs(60);

pub async fn ws_upgrade(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| run_socket(socket, state))
}

/// A connection's membership in one room.
struct Joined {
    handle: Arc<Mutex<Room>>,
    guest_id: String,
    conn_id: Uuid,
}

async fn run_socket(socket: WebSocket, state: AppState) {
    let (mut sink, mut stream) = socket.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<ServerMessage>();
    let mut writer = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let text = match serde_json::to_string(&msg) {
                Ok(t) => t,
                Err(e) => {
                    tracing::error!(error = %e, "failed to serialize server message");
                    continue;
                }
            };
            if sink.send(Message::Text(text)).await.is_err() {
                break;
            }
        }
    });

    let conn_id = Uuid::new_v4();
    let mut joined: Option<Joined> = None;
    loop {
        let frame = tokio::select! {
            read = tokio::time::timeout(READ_IDLE, stream.next()) => match read {
                Ok(Some(frame)) => frame,
                Ok(None) => break,
                Err(_) => {
                    tracing::info!("socket idle, closing");
                    break;
                }
            },
            // The writer only ends when the socket is broken; stop reading too.
            _ = &mut writer => break,
        };
        let text = match frame {
            Ok(Message::Text(t)) => t,
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => continue,
        };
        match serde_json::from_str::<ClientMessage>(&text) {
            Ok(msg) => handle_message(msg, &state, &tx, conn_id, &mut joined).await,
            Err(e) => send_error(
                &tx,
                ErrorPayload::new(ErrorCode::BadRequest, format!("malformed message: {e}")),
            ),
        }
    }

    if let Some(j) = joined.take() {
        leave(j.handle, j.guest_id, j.conn_id).await;
    }
    writer.abort();
}

fn send_error(tx: &mpsc::UnboundedSender<ServerMessage>, err: ErrorPayload) {
    let _ = tx.send(ServerMessage::Error(err));
}

async fn handle_message(
    msg: ClientMessage,
    state: &AppState,
    tx: &mpsc::UnboundedSender<ServerMessage>,
    conn_id: Uuid,
    joined: &mut Option<Joined>,
) {
    match msg {
        ClientMessage::Ping => {
            let _ = tx.send(ServerMessage::Pong);
        }
        ClientMessage::RoomJoin(payload) => {
            if let Some(prev) = joined.take() {
                leave(prev.handle, prev.guest_id, prev.conn_id).await;
            }
            match join(state, payload, tx.clone(), conn_id).await {
                Ok(j) => *joined = Some(j),
                Err(e) => send_error(tx, e),
            }
        }
        other => {
            let Some(j) = joined.as_ref() else {
                send_error(
                    tx,
                    ErrorPayload::new(ErrorCode::BadRequest, "join a room first"),
                );
                return;
            };
            let mut room = j.handle.lock().await;
            if !room.is_active_conn(&j.guest_id, j.conn_id) {
                send_error(
                    tx,
                    ErrorPayload::new(ErrorCode::OtherTab, "You joined from another tab"),
                );
                return;
            }
            let result = match other {
                ClientMessage::RoomSettings(p) => room.set_settings(&j.guest_id, p.settings),
                ClientMessage::GameStart => {
                    let seed: u64 = rand::thread_rng().gen();
                    room.start(&j.guest_id, seed)
                }
                ClientMessage::GamePlay(p) => room.play(&j.guest_id, p.card, p.sound_id),
                ClientMessage::RoomKick(p) => room.kick(&j.guest_id, &p.player_id),
                ClientMessage::ChatSend(p) => room.chat(&j.guest_id, &p.text),
                ClientMessage::EmojiSend(p) => room.emoji(&j.guest_id, &p.emoji),
                ClientMessage::SoundPlay(p) => room.play_sound(&j.guest_id, &p.sound_id),
                ClientMessage::TakeRequest => room.request_take(&j.guest_id),
                ClientMessage::TakeAnswer(p) => room.answer_take(&j.guest_id, p.accept),
                ClientMessage::RoomJoin(_) | ClientMessage::Ping => Ok(()),
            };
            match result {
                Ok(()) => timers::sync(&j.handle, &mut room),
                Err(e) => send_error(tx, e),
            }
        }
    }
}

async fn join(
    state: &AppState,
    payload: RoomJoin,
    tx: mpsc::UnboundedSender<ServerMessage>,
    conn_id: Uuid,
) -> Result<Joined, ErrorPayload> {
    let name = room::validate_name(&payload.name)?;
    let guest_id = payload.guest_id.trim().to_string();
    if guest_id.is_empty() || guest_id.len() > 64 {
        return Err(ErrorPayload::new(ErrorCode::BadRequest, "invalid guestId"));
    }
    let code = payload.code.trim().to_ascii_uppercase();
    let handle = state
        .find_room(&code)
        .await
        .ok_or_else(|| ErrorPayload::new(ErrorCode::RoomNotFound, "no such room"))?;
    {
        let mut room = handle.lock().await;
        room.join(&guest_id, &name, tx, conn_id)?;
        timers::sync(&handle, &mut room);
    }
    Ok(Joined {
        handle,
        guest_id,
        conn_id,
    })
}

/// Marks a connection's player disconnected (seat kept) and schedules the host check.
async fn leave(handle: Arc<Mutex<Room>>, guest_id: String, conn_id: Uuid) {
    let mut room = handle.lock().await;
    if let Some(gen) = room.mark_disconnected(&guest_id, conn_id) {
        timers::schedule_host_check(Arc::clone(&handle), guest_id, gen);
        timers::sync(&handle, &mut room);
    }
}
