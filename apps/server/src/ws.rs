//! WebSocket connection handling (`/ws`).
//!
//! Lock order: a room mutex may be held while taking the registry or rooms-map locks.
//! Never hold one room's mutex while locking another room (join leaves the old room only
//! after the new join succeeded and with no other room lock held).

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
    code: String,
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
        disconnect(j.handle, j.guest_id, j.conn_id).await;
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
            // A failed join keeps the current seat; the old one is released only on success.
            match join(state, payload, tx.clone(), conn_id).await {
                Ok(j) => {
                    if let Some(prev) = joined.replace(j) {
                        let same_seat = joined
                            .as_ref()
                            .is_some_and(|n| n.code == prev.code && n.guest_id == prev.guest_id);
                        if !same_seat {
                            disconnect(prev.handle, prev.guest_id, prev.conn_id).await;
                        }
                    }
                }
                Err(e) => send_error(tx, e),
            }
        }
        ClientMessage::RoomLeave => leave_room(state, tx, conn_id, joined).await,
        other => act(other, state, tx, conn_id, joined).await,
    }
}

/// Every message that needs a joined, still-bound seat.
async fn act(
    msg: ClientMessage,
    state: &AppState,
    tx: &mpsc::UnboundedSender<ServerMessage>,
    conn_id: Uuid,
    joined: &mut Option<Joined>,
) {
    let Some(j) = joined.as_ref() else {
        send_error(
            tx,
            ErrorPayload::new(ErrorCode::BadRequest, "join a room first"),
        );
        return;
    };
    let (handle, guest, code) = (Arc::clone(&j.handle), j.guest_id.clone(), j.code.clone());
    let mut room = handle.lock().await;
    if !room.is_active_conn(&guest, conn_id) {
        let stale_tab = room.has_player(&guest);
        drop(room);
        if stale_tab {
            send_error(
                tx,
                ErrorPayload::new(ErrorCode::OtherTab, "You joined from another tab"),
            );
        } else {
            // Removed by the host or the sweeper: the socket is no longer in any room.
            *joined = None;
            send_error(
                tx,
                ErrorPayload::new(ErrorCode::BadRequest, "join a room first"),
            );
        }
        return;
    }
    let result = match msg {
        ClientMessage::RoomSettings(p) => room.set_settings(&guest, p.settings),
        ClientMessage::GameStart => {
            let seed: u64 = rand::thread_rng().gen();
            room.start(&guest, seed)
        }
        ClientMessage::GamePlay(p) => room.play(&guest, p.card, p.sound_id),
        ClientMessage::RoomKick(p) => match room.kick(&guest, &p.player_id) {
            Ok(removed) => {
                state.unregister(&code, &[removed]).await;
                Ok(())
            }
            Err(e) => Err(e),
        },
        ClientMessage::RoomLock(p) => room.set_locked(&guest, p.locked),
        ClientMessage::ChatSend(p) => room.chat(&guest, &p.text),
        ClientMessage::EmojiSend(p) => room.emoji(&guest, &p.emoji),
        ClientMessage::SoundPlay(p) => room.play_sound(&guest, &p.sound_id),
        ClientMessage::TakeRequest => room.request_take(&guest),
        ClientMessage::TakeAnswer(p) => room.answer_take(&guest, p.accept),
        // Routed in `handle_message`.
        ClientMessage::RoomJoin(_) | ClientMessage::RoomLeave | ClientMessage::Ping => Ok(()),
    };
    match result {
        Ok(()) => {
            timers::sync(&handle, &mut room);
            if room.player_count() == 0 {
                state.drop_room(&code, &mut room).await;
            }
        }
        Err(e) => send_error(tx, e),
    }
}

/// `room:leave`: the leaver is told `room:left` before the socket is unbound.
async fn leave_room(
    state: &AppState,
    tx: &mpsc::UnboundedSender<ServerMessage>,
    conn_id: Uuid,
    joined: &mut Option<Joined>,
) {
    let Some(j) = joined.as_ref() else {
        send_error(
            tx,
            ErrorPayload::new(ErrorCode::BadRequest, "you are not in a room"),
        );
        return;
    };
    let (handle, guest, code) = (Arc::clone(&j.handle), j.guest_id.clone(), j.code.clone());
    let mut room = handle.lock().await;
    if !room.is_active_conn(&guest, conn_id) {
        let stale_tab = room.has_player(&guest);
        drop(room);
        if stale_tab {
            send_error(
                tx,
                ErrorPayload::new(ErrorCode::OtherTab, "You joined from another tab"),
            );
        } else {
            *joined = None;
            send_error(
                tx,
                ErrorPayload::new(ErrorCode::BadRequest, "you are not in a room"),
            );
        }
        return;
    }
    if let Err(e) = room.leave(&guest) {
        drop(room);
        send_error(tx, e);
        return;
    }
    let _ = tx.send(ServerMessage::RoomLeft);
    state.unregister(&code, std::slice::from_ref(&guest)).await;
    timers::sync(&handle, &mut room);
    if room.player_count() == 0 {
        state.drop_room(&code, &mut room).await;
    }
    drop(room);
    *joined = None;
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
    // One room per guest: the join succeeded, so the old seat (if any) is left now.
    let previous = state
        .registry
        .lock()
        .await
        .insert(guest_id.clone(), code.clone());
    if let Some(prev) = previous.filter(|prev| *prev != code) {
        leave_seat(state, &prev, &guest_id).await;
    }
    Ok(Joined {
        handle,
        code,
        guest_id,
        conn_id,
    })
}

/// Leaves a guest's seat in `code` (implicit leave when they join another room).
async fn leave_seat(state: &AppState, code: &str, guest_id: &str) {
    let Some(handle) = state.find_room(code).await else {
        return;
    };
    let mut room = handle.lock().await;
    if room.dead || room.leave(guest_id).is_err() {
        return;
    }
    state.unregister(code, &[guest_id.to_string()]).await;
    if room.player_count() == 0 {
        state.drop_room(code, &mut room).await;
    } else {
        timers::sync(&handle, &mut room);
    }
}

/// Marks a connection's player disconnected (seat kept) and schedules the host check.
async fn disconnect(handle: Arc<Mutex<Room>>, guest_id: String, conn_id: Uuid) {
    let mut room = handle.lock().await;
    if let Some(gen) = room.mark_disconnected(&guest_id, conn_id) {
        timers::schedule_host_check(Arc::clone(&handle), guest_id, gen);
        timers::sync(&handle, &mut room);
    }
}

