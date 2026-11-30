//! Lifecycle and abuse limits. Defaults match the room contract; `from_env` overrides them.

use std::{env, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// A room with nobody connected is deleted after this long.
    pub idle_ttl: Duration,
    /// A disconnected seat is removed after this long (lobby/roundOver/gameOver only).
    pub ghost_ttl: Duration,
    /// Sweeper interval.
    pub cleanup_every: Duration,
    /// POST /api/rooms per client IP in a rolling 60 s window.
    pub rooms_per_ip_per_min: u32,
    /// Global cap on live rooms.
    pub max_rooms: usize,
    /// Delay before auto-playing a LEFT player's turn.
    pub left_autoplay: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            idle_ttl: Duration::from_secs(10 * 60),
            ghost_ttl: Duration::from_secs(2 * 60),
            cleanup_every: Duration::from_secs(15),
            rooms_per_ip_per_min: 5,
            max_rooms: 1000,
            left_autoplay: Duration::from_millis(500),
        }
    }
}

/// Reads a positive integer env var; missing or invalid values yield `default`.
fn env_num(key: &str, default: u64) -> u64 {
    env::var(key)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(default)
}

impl Limits {
    pub fn from_env() -> Limits {
        let d = Limits::default();
        Limits {
            idle_ttl: Duration::from_secs(env_num("ROOM_IDLE_TTL_SECS", d.idle_ttl.as_secs())),
            ghost_ttl: Duration::from_secs(env_num("GHOST_TTL_SECS", d.ghost_ttl.as_secs())),
            cleanup_every: Duration::from_secs(env_num(
                "CLEANUP_EVERY_SECS",
                d.cleanup_every.as_secs(),
            )),
            rooms_per_ip_per_min: u32::try_from(env_num(
                "ROOMS_PER_IP_PER_MIN",
                u64::from(d.rooms_per_ip_per_min),
            ))
            .unwrap_or(d.rooms_per_ip_per_min),
            max_rooms: usize::try_from(env_num("MAX_ROOMS", d.max_rooms as u64))
                .unwrap_or(d.max_rooms),
            left_autoplay: d.left_autoplay,
        }
    }
}
