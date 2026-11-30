//! Turn auto-play timers, disconnect host transfer, and the room sweeper
//! (idle rooms, ghost seats, empty rooms, rate-limit window pruning).

use std::{sync::Arc, time::Duration};

use tokio::{
    sync::Mutex,
    time::{interval, Instant},
};

use crate::{
    room::{Room, TurnKey},
    routes::{prune_rate_map, AppState},
};

/// Auto-play delay for a disconnected turn player when the turn timer is off or longer.
pub const DISCONNECTED_GRACE_SECS: u64 = 10;
/// A host who stays disconnected this long hands the host role over.
pub const HOST_GRACE: Duration = Duration::from_secs(60);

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
    let Some(delay) = turn_delay(room.settings.turn_seconds, key, room.left_autoplay) else {
        return;
    };
    room.turn_deadline = Some(epoch_ms() + delay.as_millis() as u64);
    let gen = room.timer_gen;
    let handle = Arc::clone(handle);
    tokio::spawn(async move {
        tokio::time::sleep(delay).await;
        fire(handle, gen).await;
    });
}

fn turn_delay(turn_seconds: u8, key: TurnKey, left_autoplay: Duration) -> Option<Duration> {
    if key.left {
        return Some(left_autoplay);
    }
    match (key.disconnected, turn_seconds) {
        (false, 0) => None,
        (false, s) => Some(Duration::from_secs(u64::from(s))),
        (true, 0) => Some(Duration::from_secs(DISCONNECTED_GRACE_SECS)),
        (true, s) => Some(Duration::from_secs(u64::from(s).min(DISCONNECTED_GRACE_SECS))),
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
    let key = room.turn_key();
    let played = match room.auto_play_card(seat) {
        Some(card) => {
            tracing::info!(seat, ?card, "turn timed out, auto-playing");
            match room.play_seat(seat, card, None) {
                Ok(()) => true,
                Err(e) => {
                    tracing::warn!(error = %e.message, seat, "auto-play rejected");
                    false
                }
            }
        }
        None => {
            tracing::warn!(seat, "no card to auto-play");
            false
        }
    };
    if !played {
        // First failure on this turn: clear `armed` so `sync` re-arms it. A second failure
        // on the same turn key leaves it armed, so the table is not re-armed in a hot loop.
        if room.failed_turn == key {
            tracing::warn!(seat, "auto-play failed twice for this turn, not re-arming");
        } else {
            room.failed_turn = key;
            room.armed = None;
        }
    }
    sync(&handle, &mut room);
}

/// After a disconnect: hand the host role over if the host stays away for `HOST_GRACE`.
pub fn schedule_host_check(handle: Arc<Mutex<Room>>, guest_id: String, disconnect_gen: u64) {
    tokio::spawn(async move {
        tokio::time::sleep(HOST_GRACE).await;
        let mut room = handle.lock().await;
        if room.still_disconnected_since(&guest_id, disconnect_gen) && room.is_host_guest(&guest_id)
        {
            if room.transfer_host() {
                tracing::info!(room = %room.code_str(), "host passed to another player");
            }
            sync(&handle, &mut room);
        }
    });
}

/// One sweep: drops ghost seats (lobby/roundOver/gameOver), then deletes rooms that are
/// idle for `limits.idle_ttl` or have lost their last seat. Returns how many rooms were removed.
///
/// The rooms map lock is only held briefly (to snapshot handles and to remove a room).
/// A room mutex may be held while the map lock is taken; never the reverse.
pub async fn cleanup_once(state: &AppState) -> usize {
    let handles: Vec<(String, Arc<Mutex<Room>>)> = state
        .rooms
        .read()
        .await
        .iter()
        .map(|(code, handle)| (code.clone(), Arc::clone(handle)))
        .collect();
    let now = Instant::now();
    let mut removed = 0;
    for (code, handle) in handles {
        let mut room = handle.lock().await;
        let ghosts = room.sweep_ghosts(now, state.limits.ghost_ttl);
        state.unregister(&code, &ghosts).await;
        let idle = room
            .idle_for(now)
            .is_some_and(|d| d >= state.limits.idle_ttl);
        // Never-joined rooms wait out the idle TTL; emptied ones go on the next sweep.
        let emptied = room.seated_once && room.player_count() == 0;
        if idle || emptied {
            state.drop_room(&code, &mut room).await;
            removed += 1;
        } else if !ghosts.is_empty() {
            sync(&handle, &mut room);
        }
    }
    let mut rate = state.room_rate.lock().await;
    prune_rate_map(&mut rate, now);
    removed
}

/// Runs `cleanup_once` every `limits.cleanup_every` for the life of the process.
pub fn spawn_cleanup(state: AppState) {
    tokio::spawn(async move {
        let mut tick = interval(state.limits.cleanup_every);
        loop {
            tick.tick().await;
            let removed = cleanup_once(&state).await;
            if removed > 0 {
                tracing::info!(removed, "removed idle or empty rooms");
            }
        }
    });
}

fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}
