//! Turn auto-play timers, disconnect host transfer, and idle room cleanup.

use std::{sync::Arc, time::Duration};

use tokio::{sync::Mutex, time::interval};

use crate::{
    room::{Room, TurnKey},
    routes::Rooms,
};

/// Auto-play delay for a disconnected turn player when the turn timer is off or longer.
pub const DISCONNECTED_GRACE_SECS: u64 = 10;
/// A host who stays disconnected this long hands the host role over.
pub const HOST_GRACE: Duration = Duration::from_secs(60);
/// Rooms with no connected players for this long are removed.
pub const IDLE_TTL: Duration = Duration::from_secs(30 * 60);
const CLEANUP_EVERY: Duration = Duration::from_secs(60);

/// Broadcasts state and re-arms the turn timer. Call after every locked mutation.
pub fn sync(handle: &Arc<Mutex<Room>>, room: &mut Room) {
    arm(handle, room);
    room.refresh_idle();
    room.broadcast_state();
}

/// Ensures exactly one live auto-play timer exists for the current turn.
/// Stale timers are invalidated by bumping `timer_gen`.
fn arm(handle: &Arc<Mutex<Room>>, room: &mut Room) {
    let desired = room.turn_key();
    if desired == room.armed {
        return;
    }
    room.armed = desired;
    room.timer_gen += 1;
    room.turn_deadline = None;
    let Some(key) = desired else {
        return;
    };
    let Some(secs) = timer_secs(room.settings.turn_seconds, key) else {
        return;
    };
    let deadline_ms = epoch_ms() + secs * 1000;
    room.turn_deadline = Some(deadline_ms);
    let gen = room.timer_gen;
    let handle = Arc::clone(handle);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(secs)).await;
        fire(handle, gen).await;
    });
}

fn timer_secs(turn_seconds: u8, key: TurnKey) -> Option<u64> {
    match (key.disconnected, turn_seconds) {
        (false, 0) => None,
        (false, s) => Some(u64::from(s)),
        (true, 0) => Some(DISCONNECTED_GRACE_SECS),
        (true, s) => Some(u64::from(s).min(DISCONNECTED_GRACE_SECS)),
    }
}

async fn fire(handle: Arc<Mutex<Room>>, gen: u64) {
    let mut room = handle.lock().await;
    if room.timer_gen != gen {
        return;
    }
    let Some(seat) = room.current_turn_seat() else {
        return;
    };
    let Some(card) = room.auto_play_card(seat) else {
        return;
    };
    tracing::info!(seat, ?card, "turn timed out, auto-playing");
    if let Err(e) = room.play_seat(seat, card, None) {
        tracing::warn!(error = %e.message, "auto-play rejected");
    }
    sync(&handle, &mut room);
}

/// After a disconnect: hand the host role over if the host stays away for `HOST_GRACE`.
pub fn schedule_host_check(handle: Arc<Mutex<Room>>, guest_id: String, disconnect_gen: u64) {
    tokio::spawn(async move {
        tokio::time::sleep(HOST_GRACE).await;
        let mut room = handle.lock().await;
        if room.still_disconnected_since(&guest_id, disconnect_gen) && room.host_id() == guest_id {
            if room.transfer_host() {
                tracing::info!(room = %room.code_str(), "host passed to another player");
            }
            sync(&handle, &mut room);
        }
    });
}

/// Removes rooms that have had no connected players for `IDLE_TTL`. Returns how many were removed.
pub async fn cleanup_once(rooms: &Rooms, ttl: Duration) -> usize {
    let mut map = rooms.write().await;
    let mut dead = Vec::new();
    for (code, handle) in map.iter() {
        let room = handle.lock().await;
        if room
            .idle_for(tokio::time::Instant::now())
            .is_some_and(|d| d >= ttl)
        {
            dead.push(code.clone());
        }
    }
    for code in &dead {
        map.remove(code);
    }
    dead.len()
}

/// Runs `cleanup_once` every minute for the life of the process.
pub fn spawn_cleanup(rooms: Rooms) {
    tokio::spawn(async move {
        let mut tick = interval(CLEANUP_EVERY);
        loop {
            tick.tick().await;
            let removed = cleanup_once(&rooms, IDLE_TTL).await;
            if removed > 0 {
                tracing::info!(removed, "removed idle rooms");
            }
        }
    });
}

fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
