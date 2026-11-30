//! Room state and game-flow rules. Pure logic: no sockets, no timers.
//! Methods return `ErrorPayload` for rule violations and push events into
//! player channels; the caller (ws/timers) follows up with `timers::sync`.
//!
//! Two ids per seat: `guest_id` is the client's secret credential (only ever used as
//! input); `id` is the server-generated public id that every outbound message carries.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use rand::Rng;
use thulla_engine::{Card, EngineError, Game, Settings, TrickKind};
use thulla_protocol::{
    ChatMessage, EmojiSent, ErrorCode, ErrorPayload, HandUpdate, LastRound, Pack, PlayerView, RoomStatus,
    RoomView, ServerMessage, SoundDef, SoundPlayed, TakeRequestView, TrickPlay, TrickResolved,
};
use tokio::{sync::mpsc::UnboundedSender, time::Instant};
use uuid::Uuid;

use crate::limits::Limits;

pub const MAX_PLAYERS: usize = 10;
pub const MIN_PLAYERS: usize = 3;
pub const MAX_NAME_CHARS: usize = 16;
pub const MAX_TARGET_POINTS: u8 = 50;
pub const ALLOWED_TURN_SECONDS: [u8; 5] = [0, 7, 15, 30, 60];
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const CODE_LEN: usize = 6;
const PUBLIC_ID_LEN: usize = 10;
/// The only emoji reactions a player may send.
pub const EMOJI_REACTIONS: [&str; 12] = [
    "😂", "🔥", "😡", "👏", "🤣", "😭", "🙏", "💀", "🥳", "👀", "😎", "🤡",
];
/// Minimum gap between two chat lines or emoji reactions from one player (shared).
const CHAT_INTERVAL: Duration = Duration::from_millis(600);
const EMOJI_INTERVAL: Duration = Duration::from_millis(600);
/// Minimum gap between two soundboard plays from one player.
const SOUND_INTERVAL: Duration = Duration::from_millis(2000);

/// A seat-holder. Seat == index in `Room::players`.
#[derive(Debug)]
pub struct Player {
    /// Public id: what every outbound message carries.
    pub id: String,
    /// Secret credential from `room:join`. Never sent to any client.
    pub guest_id: String,
    pub name: String,
    pub connected: bool,
    /// Connection currently bound to this player (None when disconnected).
    pub conn_id: Option<Uuid>,
    pub sender: Option<UnboundedSender<ServerMessage>>,
    pub total_penalty: u32,
    /// Bumped on every disconnect so stale host-transfer timers are ignored.
    pub disconnect_gen: u64,
    /// When the seat last lost its connection (ghost removal clock).
    pub disconnected_since: Option<Instant>,
    /// Left mid-round: auto-played until the round ends, then removed.
    pub left: bool,
    /// Last accepted chat line (rate limit).
    pub last_chat: Option<Instant>,
    /// Last accepted emoji reaction (rate limit, independent of chat).
    pub last_emoji: Option<Instant>,
    /// Last accepted soundboard play (rate limit).
    pub last_sound: Option<Instant>,
}

/// Identifies whose turn is armed for the auto-play timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnKey {
    pub seq: u64,
    pub seat: usize,
    pub disconnected: bool,
    pub left: bool,
}

pub struct Room {
    pub(crate) code: String,
    /// Public id of the host.
    pub(crate) host_id: String,
    pub(crate) settings: Settings,
    pub(crate) status: RoomStatus,
    pub(crate) round: u32,
    pub(crate) players: Vec<Player>,
    pub(crate) game: Option<Game>,
    pub(crate) last_round: Option<LastRound>,
    pub(crate) winner_id: Option<String>,
    pub(crate) sounds: Arc<Vec<SoundDef>>,
    /// Incremented every time a turn is handed out (or a game/round starts).
    pub(crate) turn_seq: u64,
    pub(crate) armed: Option<TurnKey>,
    pub(crate) turn_deadline: Option<u64>,
    pub(crate) timer_gen: u64,
    /// When the room last had zero connected players.
    pub(crate) idle_since: Option<Instant>,
    /// Pending "take cards" request: (asking seat, asked seat).
    pub(crate) take_request: Option<(usize, usize)>,
    /// Guest ids removed by the host; they may not rejoin this room.
    pub(crate) banned: BTreeSet<String>,
    /// Host lock: new players cannot join.
    pub(crate) locked: bool,
    /// Delay before auto-playing a left player's turn.
    pub(crate) left_autoplay: Duration,
    /// A player has held a seat here; with none left the sweeper deletes the room.
    pub(crate) seated_once: bool,
    /// Set (under this room's lock) once the room is removed from the rooms map.
    pub(crate) dead: bool,
    /// Turn whose auto-play failed last time; a second failure on it stops re-arming.
    pub(crate) failed_turn: Option<TurnKey>,
}

impl Room {
    pub fn new(code: String, sounds: Arc<Vec<SoundDef>>) -> Room {
        Room {
            code,
            host_id: String::new(),
            settings: Settings::default(),
            status: RoomStatus::Lobby,
            round: 1,
            players: Vec::new(),
            game: None,
            last_round: None,
            winner_id: None,
            sounds,
            turn_seq: 0,
            armed: None,
            turn_deadline: None,
            timer_gen: 0,
            idle_since: Some(Instant::now()),
            take_request: None,
            banned: BTreeSet::new(),
            locked: false,
            left_autoplay: Limits::default().left_autoplay,
            seated_once: false,
            dead: false,
            failed_turn: None,
        }
    }

    pub fn status(&self) -> RoomStatus {
        self.status
    }

    pub fn player_count(&self) -> usize {
        self.players.len()
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn connected_count(&self) -> usize {
        self.players.iter().filter(|p| p.connected).count()
    }

    /// Public id of the host.
    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    pub fn code_str(&self) -> &str {
        &self.code
    }

    /// Guest ids of every seated player (for registry cleanup).
    pub fn guest_ids(&self) -> Vec<String> {
        self.players.iter().map(|p| p.guest_id.clone()).collect()
    }

    /// True if the guest is still disconnected from the disconnect that produced `gen`.
    pub fn still_disconnected_since(&self, guest_id: &str, gen: u64) -> bool {
        self.players
            .iter()
            .any(|p| p.guest_id == guest_id && !p.connected && p.disconnect_gen == gen)
    }

    pub fn has_player(&self, guest_id: &str) -> bool {
        self.index_of_guest(guest_id).is_some()
    }

    pub fn is_host_guest(&self, guest_id: &str) -> bool {
        self.index_of_guest(guest_id)
            .is_some_and(|s| self.players[s].id == self.host_id)
    }

    fn index_of_guest(&self, guest_id: &str) -> Option<usize> {
        self.players.iter().position(|p| p.guest_id == guest_id)
    }

    fn index_of_public(&self, public_id: &str) -> Option<usize> {
        self.players.iter().position(|p| p.id == public_id)
    }

    fn seat_of(&self, guest_id: &str) -> Result<usize, ErrorPayload> {
        self.index_of_guest(guest_id)
            .ok_or_else(|| ErrorPayload::new(ErrorCode::BadRequest, "you are not in this room"))
    }

    fn require_host(&self, guest_id: &str) -> Result<(), ErrorPayload> {
        if self.is_host_guest(guest_id) {
            Ok(())
        } else {
            Err(ErrorPayload::new(
                ErrorCode::NotHost,
                "only the host can do that",
            ))
        }
    }

    /// Unique display name: exact duplicates get " 2", " 3", ... (base truncated to fit 16 chars).
    fn unique_name(&self, base: &str, exclude_guest: Option<&str>) -> String {
        let taken = |n: &str| {
            self.players
                .iter()
                .any(|p| p.name == n && Some(p.guest_id.as_str()) != exclude_guest)
        };
        if !taken(base) {
            return base.to_string();
        }
        for i in 2u32.. {
            let suffix = format!(" {i}");
            let room_for_base = MAX_NAME_CHARS - suffix.chars().count();
            let stem: String = base.chars().take(room_for_base).collect();
            let candidate = format!("{stem}{suffix}");
            if !taken(&candidate) {
                return candidate;
            }
        }
        unreachable!("unbounded suffix search always terminates")
    }

    /// Random public id, unique in the room and never equal to a guest id in it.
    fn new_public_id(&self, joining_guest: &str) -> String {
        let mut rng = rand::thread_rng();
        loop {
            let candidate: String = (0..PUBLIC_ID_LEN)
                .map(|_| CODE_ALPHABET[rng.gen_range(0..CODE_ALPHABET.len())] as char)
                .collect();
            let clash = candidate == joining_guest
                || self
                    .players
                    .iter()
                    .any(|p| p.id == candidate || p.guest_id == candidate);
            if !clash {
                return candidate;
            }
        }
    }

    // ----- lobby operations -------------------------------------------------

    /// First join creates the seat (and becomes host if none). Same guestId rejoins its seat.
    /// Joins during `playing` are only accepted for an existing, not-left guestId.
    pub fn join(
        &mut self,
        guest_id: &str,
        name: &str,
        tx: UnboundedSender<ServerMessage>,
        conn_id: Uuid,
    ) -> Result<(), ErrorPayload> {
        if self.dead {
            return Err(ErrorPayload::new(ErrorCode::RoomNotFound, "no such room"));
        }
        if self.banned.contains(guest_id) {
            return Err(ErrorPayload::new(
                ErrorCode::Kicked,
                "You were removed from this room",
            ));
        }
        if let Some(idx) = self.index_of_guest(guest_id) {
            if self.players[idx].left {
                return Err(ErrorPayload::new(
                    ErrorCode::GameInProgress,
                    "a round is in progress",
                ));
            }
            let display = if self.players[idx].name == name {
                None
            } else {
                Some(self.unique_name(name, Some(guest_id)))
            };
            let p = &mut self.players[idx];
            // A second tab takes the seat; the old connection is told it lost the seat.
            if let Some(old) = p.sender.take() {
                let _ = old.send(ServerMessage::Error(ErrorPayload::new(
                    ErrorCode::OtherTab,
                    "You joined from another tab",
                )));
            }
            p.connected = true;
            p.conn_id = Some(conn_id);
            p.sender = Some(tx);
            p.disconnected_since = None;
            if let Some(n) = display {
                p.name = n;
            }
            self.recover_host();
            return Ok(());
        }
        if self.locked {
            return Err(ErrorPayload::new(ErrorCode::RoomLocked, "This room is locked"));
        }
        if self.status == RoomStatus::Playing {
            return Err(ErrorPayload::new(
                ErrorCode::GameInProgress,
                "a round is in progress",
            ));
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err(ErrorPayload::new(ErrorCode::RoomFull, "room is full"));
        }
        let public_id = self.new_public_id(guest_id);
        let unique = self.unique_name(name, None);
        self.players.push(Player {
            id: public_id.clone(),
            guest_id: guest_id.to_string(),
            name: unique,
            connected: true,
            conn_id: Some(conn_id),
            sender: Some(tx),
            total_penalty: 0,
            disconnect_gen: 0,
            disconnected_since: None,
            left: false,
            last_chat: None,
            last_emoji: None,
            last_sound: None,
        });
        if self.host_id.is_empty() {
            self.host_id = public_id;
        }
        self.seated_once = true;
        self.recover_host();
        Ok(())
    }

    /// If the host role is stranded on a disconnected player, hand it to a connected one.
    fn recover_host(&mut self) {
        let host_offline = self
            .players
            .iter()
            .any(|p| p.id == self.host_id && !p.connected);
        if host_offline {
            self.transfer_host();
        }
    }

    /// True if `conn_id` is the live connection bound to this guest (not a stale tab).
    pub fn is_active_conn(&self, guest_id: &str, conn_id: Uuid) -> bool {
        self.players
            .iter()
            .any(|p| p.guest_id == guest_id && p.conn_id == Some(conn_id))
    }

    /// Marks the player disconnected if `conn_id` is still their live connection.
    /// Returns the new disconnect generation when a change was made.
    pub fn mark_disconnected(&mut self, guest_id: &str, conn_id: Uuid) -> Option<u64> {
        let idx = self.index_of_guest(guest_id)?;
        let p = &mut self.players[idx];
        if p.conn_id != Some(conn_id) {
            return None;
        }
        p.connected = false;
        p.conn_id = None;
        p.sender = None;
        p.disconnect_gen += 1;
        p.disconnected_since = Some(Instant::now());
        Some(p.disconnect_gen)
    }

    /// Host passes to the lowest-seat connected player other than the current host.
    /// Returns true if the host changed.
    pub fn transfer_host(&mut self) -> bool {
        let next = self
            .players
            .iter()
            .find(|p| p.connected && p.id != self.host_id)
            .map(|p| p.id.clone());
        match next {
            Some(id) => {
                self.host_id = id;
                true
            }
            None => false,
        }
    }

    /// Who takes the host role when the current host goes away: the first connected,
    /// non-left player by seat order, else the first remaining seat. "" if nobody is left.
    /// Preference: connected and not left, then connected, then not left, then any seat.
    /// A host picked while offline is handed over by `recover_host` when someone rejoins.
    fn pick_host(&self, leaving_public_id: &str) -> String {
        let others: Vec<&Player> = self
            .players
            .iter()
            .filter(|p| p.id != leaving_public_id)
            .collect();
        others
            .iter()
            .find(|p| p.connected && !p.left)
            .or_else(|| others.iter().find(|p| p.connected))
            .or_else(|| others.iter().find(|p| !p.left))
            .or_else(|| others.first())
            .map(|p| p.id.clone())
            .unwrap_or_default()
    }

    /// Removes a seat outright (kick, ghost sweep, lobby leave, end-of-round removal).
    /// Returns the removed guest id so the caller can drop its registry entry.
    fn remove_seat(&mut self, idx: usize) -> String {
        let removed = self.players.remove(idx);
        if self.host_id == removed.id {
            self.host_id = self.pick_host(&removed.id);
        }
        removed.guest_id
    }

    /// `room:leave`. Lobby/roundOver/gameOver: the seat is removed. Playing: the seat stays
    /// as `left` (auto-played, removed when the round ends). The host role moves at once.
    pub fn leave(&mut self, guest_id: &str) -> Result<(), ErrorPayload> {
        let idx = self.seat_of(guest_id)?;
        if self.status != RoomStatus::Playing {
            self.remove_seat(idx);
            return Ok(());
        }
        let public_id = self.players[idx].id.clone();
        if self.host_id == public_id {
            self.host_id = self.pick_host(&public_id);
        }
        let p = &mut self.players[idx];
        p.left = true;
        p.connected = false;
        p.conn_id = None;
        p.sender = None;
        p.disconnected_since = Some(Instant::now());
        if self.take_request.is_some_and(|(a, b)| a == idx || b == idx) {
            self.take_request = None;
        }
        Ok(())
    }

    /// Removes disconnected seats past `ttl` in lobby/roundOver/gameOver. Playing rooms keep
    /// their seats (auto-play moves the game). Returns the removed guest ids.
    pub fn sweep_ghosts(&mut self, now: Instant, ttl: Duration) -> Vec<String> {
        if self.status == RoomStatus::Playing {
            return Vec::new();
        }
        let mut gone = Vec::new();
        let mut idx = self.players.len();
        while idx > 0 {
            idx -= 1;
            let p = &self.players[idx];
            let stale = !p.connected
                && !p.left
                && p.disconnected_since
                    .is_some_and(|t| now.saturating_duration_since(t) >= ttl);
            if stale {
                gone.push(self.remove_seat(idx));
            }
        }
        gone
    }

    /// Any joined player can chat; the message is broadcast to the room and not stored.
    /// Lines over the rate limit are dropped silently.
    pub fn chat(&mut self, guest_id: &str, text: &str) -> Result<(), ErrorPayload> {
        let seat = self.seat_of(guest_id)?;
        let text = text.trim();
        if text.is_empty() || text.chars().count() > 200 {
            return Err(ErrorPayload::new(
                ErrorCode::BadRequest,
                "chat must be 1 to 200 characters",
            ));
        }
        if !allow(&mut self.players[seat].last_chat, CHAT_INTERVAL) {
            return Ok(());
        }
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        self.broadcast(&ServerMessage::ChatMessage(ChatMessage {
            player_id: self.players[seat].id.clone(),
            text: text.to_string(),
            at,
        }));
        Ok(())
    }

    /// Any joined player can send an emoji from `EMOJI_REACTIONS`, in any room status.
    /// Over the rate limit it is dropped silently.
    pub fn emoji(&mut self, guest_id: &str, emoji: &str) -> Result<(), ErrorPayload> {
        let seat = self.seat_of(guest_id)?;
        if !EMOJI_REACTIONS.contains(&emoji) {
            return Err(ErrorPayload::new(ErrorCode::BadRequest, "unsupported emoji"));
        }
        if !allow(&mut self.players[seat].last_emoji, EMOJI_INTERVAL) {
            return Ok(());
        }
        self.broadcast(&ServerMessage::Emoji(EmojiSent {
            player_id: self.players[seat].id.clone(),
            emoji: emoji.to_string(),
        }));
        Ok(())
    }

    /// Any joined player can play a soundboard clip the room may use (same rule as `play`).
    /// Over the rate limit it is dropped silently.
    pub fn play_sound(&mut self, guest_id: &str, sound_id: &str) -> Result<(), ErrorPayload> {
        let seat = self.seat_of(guest_id)?;
        if self.accepted_sound(Some(sound_id)).is_none() {
            return Err(ErrorPayload::new(ErrorCode::BadRequest, "sound not available"));
        }
        if !allow(&mut self.players[seat].last_sound, SOUND_INTERVAL) {
            return Ok(());
        }
        self.broadcast(&ServerMessage::SoundPlayed(SoundPlayed {
            player_id: self.players[seat].id.clone(),
            sound_id: sound_id.to_string(),
        }));
        Ok(())
    }

    /// Host-only, not during play. `target_public_id` is the victim's public id. The victim
    /// is told KICKED, banned from this room, and their seat removed. Returns their guest id.
    pub fn kick(&mut self, by: &str, target_public_id: &str) -> Result<String, ErrorPayload> {
        self.require_host(by)?;
        if self.status == RoomStatus::Playing {
            return Err(ErrorPayload::new(
                ErrorCode::GameInProgress,
                "cannot kick during a round",
            ));
        }
        let me = self.seat_of(by)?;
        if self.players[me].id == target_public_id {
            return Err(ErrorPayload::new(
                ErrorCode::BadRequest,
                "cannot kick yourself",
            ));
        }
        let idx = self
            .index_of_public(target_public_id)
            .ok_or_else(|| ErrorPayload::new(ErrorCode::BadRequest, "no such player"))?;
        if let Some(tx) = &self.players[idx].sender {
            let _ = tx.send(ServerMessage::Error(ErrorPayload::new(
                ErrorCode::Kicked,
                "You were removed by the host",
            )));
        }
        self.banned.insert(self.players[idx].guest_id.clone());
        Ok(self.remove_seat(idx))
    }

    /// Host-only. Lock or unlock the room against new players.
    pub fn set_locked(&mut self, by: &str, locked: bool) -> Result<(), ErrorPayload> {
        self.require_host(by)?;
        self.locked = locked;
        Ok(())
    }

    /// Host-only; allowed outside `playing`.
    pub fn set_settings(&mut self, by: &str, settings: Settings) -> Result<(), ErrorPayload> {
        self.require_host(by)?;
        if self.status == RoomStatus::Playing {
            return Err(ErrorPayload::new(
                ErrorCode::GameInProgress,
                "settings locked during a round",
            ));
        }
        if !ALLOWED_TURN_SECONDS.contains(&settings.turn_seconds) {
            return Err(ErrorPayload::new(
                ErrorCode::BadRequest,
                "turnSeconds must be one of 0, 7, 15, 30, 60",
            ));
        }
        if settings.target_points == 0 || settings.target_points > MAX_TARGET_POINTS {
            return Err(ErrorPayload::new(
                ErrorCode::BadRequest,
                format!("targetPoints must be 1..={MAX_TARGET_POINTS}"),
            ));
        }
        self.settings = settings;
        Ok(())
    }

    /// Host-only. Lobby/gameOver start a new game (penalties reset); roundOver starts the next round.
    pub fn start(&mut self, by: &str, seed: u64) -> Result<(), ErrorPayload> {
        self.require_host(by)?;
        if self.status == RoomStatus::Playing {
            return Err(ErrorPayload::new(
                ErrorCode::GameInProgress,
                "a round is already in progress",
            ));
        }
        if self.players.len() < MIN_PLAYERS {
            return Err(ErrorPayload::new(
                ErrorCode::NotEnoughPlayers,
                format!("need at least {MIN_PLAYERS} players"),
            ));
        }
        let game = Game::new(self.players.len(), &self.settings, seed)
            .map_err(|e| ErrorPayload::new(ErrorCode::BadRequest, e.to_string()))?;
        match self.status {
            RoomStatus::RoundOver => self.round += 1,
            _ => {
                self.round = 1;
                for p in &mut self.players {
                    p.total_penalty = 0;
                }
                self.winner_id = None;
            }
        }
        self.last_round = None;
        self.take_request = None;
        self.game = Some(game);
        self.status = RoomStatus::Playing;
        self.turn_seq += 1;
        Ok(())
    }

    // ----- play --------------------------------------------------------------

    pub fn play(
        &mut self,
        guest_id: &str,
        card: Card,
        sound_id: Option<String>,
    ) -> Result<(), ErrorPayload> {
        let seat = self.seat_of(guest_id)?;
        self.play_seat(seat, card, sound_id)
    }

    /// Plays a card for `seat`, broadcasting `trick:resolved` if a trick finished.
    pub fn play_seat(
        &mut self,
        seat: usize,
        card: Card,
        sound_id: Option<String>,
    ) -> Result<(), ErrorPayload> {
        let outcome = {
            let game = match (self.status, self.game.as_mut()) {
                (RoomStatus::Playing, Some(g)) => g,
                _ => {
                    return Err(ErrorPayload::new(
                        ErrorCode::BadRequest,
                        "no round in progress",
                    ))
                }
            };
            if game.current_turn() != Some(seat) {
                return Err(ErrorPayload::new(ErrorCode::NotYourTurn, "not your turn"));
            }
            game.play(seat, card).map_err(engine_error)?
        };
        self.turn_seq += 1;
        // Playing a card withdraws any pending take request.
        self.take_request = None;

        if let Some(trick) = outcome.trick {
            let from_player = trick.from.map(|s| self.players[s].id.clone());
            let sound = if trick.kind == TrickKind::Thulla && trick.from == Some(seat) {
                self.accepted_sound(sound_id.as_deref())
            } else {
                None
            };
            let event = TrickResolved {
                kind: trick.kind,
                from_player,
                winner: self.players[trick.winner].id.clone(),
                sound_id: sound,
                cards: trick
                    .cards
                    .iter()
                    .map(|&(s, card)| TrickPlay {
                        player_id: self.players[s].id.clone(),
                        card,
                    })
                    .collect(),
            };
            self.broadcast(&ServerMessage::TrickResolved(event));
        }
        if outcome.round_over {
            self.finish_round();
        }
        Ok(())
    }

    /// Seat whose cards `seat` may ask to take now (nothing pending; the engine checks the credit).
    /// A target who left mid-round can never answer, so it is never offered.
    fn take_target(&self, seat: usize) -> Option<usize> {
        if self.status != RoomStatus::Playing || self.take_request.is_some() {
            return None;
        }
        let target = self.game.as_ref()?.take_target(seat)?;
        (!self.players[target].left).then_some(target)
    }

    pub fn request_take(&mut self, guest_id: &str) -> Result<(), ErrorPayload> {
        let seat = self.seat_of(guest_id)?;
        let target = self.take_target(seat).ok_or_else(|| {
            ErrorPayload::new(ErrorCode::BadRequest, "you can't take cards right now")
        })?;
        self.take_request = Some((seat, target));
        Ok(())
    }

    pub fn answer_take(&mut self, guest_id: &str, accept: bool) -> Result<(), ErrorPayload> {
        let seat = self.seat_of(guest_id)?;
        let Some((from, to)) = self.take_request.filter(|&(_, to)| to == seat) else {
            return Err(ErrorPayload::new(ErrorCode::BadRequest, "no request to answer"));
        };
        self.take_request = None;
        if !accept {
            if let Some(game) = self.game.as_mut() {
                game.forfeit_take(from);
            }
            return Ok(());
        }
        let game = self
            .game
            .as_mut()
            .ok_or_else(|| ErrorPayload::new(ErrorCode::BadRequest, "no round in progress"))?;
        if game.take_target(from) != Some(to) {
            return Err(ErrorPayload::new(ErrorCode::BadRequest, "request expired"));
        }
        let outcome = game.take_cards(from).map_err(engine_error)?;
        // New hand for the leader: give them a fresh turn timer.
        self.turn_seq += 1;
        if outcome.round_over {
            self.finish_round();
        }
        Ok(())
    }

    /// The seat whose turn it is while playing.
    pub fn current_turn_seat(&self) -> Option<usize> {
        if self.status == RoomStatus::Playing {
            self.game.as_ref().and_then(Game::current_turn)
        } else {
            None
        }
    }

    pub fn auto_play_card(&self, seat: usize) -> Option<Card> {
        self.game.as_ref().and_then(|g| g.auto_play_card(seat))
    }

    fn accepted_sound(&self, requested: Option<&str>) -> Option<String> {
        let id = requested?;
        let def = self.sounds.iter().find(|s| s.id == id)?;
        let allowed = def.pack == Pack::Classic || self.settings.adult_sounds;
        allowed.then(|| id.to_string())
    }

    /// Lowest total wins; ties go to the earlier finisher. Only seats still in the room count.
    fn lowest_total(&self, finish_ids: &[String]) -> Option<String> {
        self.players
            .iter()
            .min_by_key(|p| {
                let pos = finish_ids
                    .iter()
                    .position(|f| *f == p.id)
                    .unwrap_or(usize::MAX);
                (p.total_penalty, pos)
            })
            .map(|p| p.id.clone())
    }

    /// Applies penalties, records lastRound, removes seats that left mid-round, then moves to
    /// roundOver, or gameOver when a total reached the target or fewer than 3 seats remain.
    fn finish_round(&mut self) {
        let Some(game) = self.game.take() else {
            return;
        };
        let penalties = game.penalties();
        let finish_seats: Vec<usize> = game.finish_order().to_vec();
        let bhabhi_seat = game.bhabhi();

        let finish_ids: Vec<String> = finish_seats
            .iter()
            .map(|&s| self.players[s].id.clone())
            .collect();
        let mut by_player = BTreeMap::new();
        for (seat, &pen) in penalties.iter().enumerate() {
            let p = &mut self.players[seat];
            p.total_penalty += u32::from(pen);
            by_player.insert(p.id.clone(), pen);
        }
        let bhabhi_id = bhabhi_seat
            .map(|s| self.players[s].id.clone())
            .or_else(|| finish_ids.last().cloned())
            .unwrap_or_default();
        self.last_round = Some(LastRound {
            finish_order: finish_ids.clone(),
            bhabhi_id,
            penalties: by_player,
        });

        let target = u32::from(self.settings.target_points);
        let over_target = self.players.iter().any(|p| p.total_penalty >= target);
        // Penalties are booked; now drop the seats that left mid-round.
        let mut idx = self.players.len();
        while idx > 0 {
            idx -= 1;
            if self.players[idx].left {
                self.remove_seat(idx);
            }
        }
        if over_target || self.players.len() < MIN_PLAYERS {
            self.winner_id = self.lowest_total(&finish_ids);
            self.status = RoomStatus::GameOver;
        } else {
            self.status = RoomStatus::RoundOver;
        }
    }

    // ----- views and broadcast -----------------------------------------------

    /// Personalised view for the guest `viewer` (their secret guest id, never sent out).
    /// `you` is the viewer's public id.
    pub fn view_for(&self, viewer: &str) -> RoomView {
        let game = self.game.as_ref();
        let viewer_seat = self.index_of_guest(viewer);
        let players = self
            .players
            .iter()
            .enumerate()
            .map(|(seat, p)| PlayerView {
                id: p.id.clone(),
                name: p.name.clone(),
                seat,
                connected: p.connected,
                card_count: game.map_or(0, |g| g.hand_len(seat)),
                out: game.is_some_and(|g| g.is_out(seat)),
                total_penalty: p.total_penalty,
                left: p.left,
            })
            .collect();
        RoomView {
            code: self.code.clone(),
            you: viewer_seat
                .map(|s| self.players[s].id.clone())
                .unwrap_or_default(),
            host_id: self.host_id.clone(),
            status: self.status,
            settings: self.settings.clone(),
            round: self.round,
            players,
            turn_player_id: self.current_turn_seat().map(|s| self.players[s].id.clone()),
            turn_deadline: self.turn_deadline,
            lead_suit: game.and_then(Game::lead_suit),
            trick: game
                .map(|g| {
                    g.current_trick()
                        .iter()
                        .map(|&(s, card)| TrickPlay {
                            player_id: self.players[s].id.clone(),
                            card,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            waste_count: game.map_or(0, Game::waste_len),
            is_first_trick: game.is_some_and(Game::is_first_trick),
            last_round: self.last_round.clone(),
            winner_id: self.winner_id.clone(),
            take_request: self.take_request.map(|(from, to)| TakeRequestView {
                from: self.players[from].id.clone(),
                to: self.players[to].id.clone(),
            }),
            can_take_from: viewer_seat
                .and_then(|s| self.take_target(s))
                .map(|t| self.players[t].id.clone()),
            locked: self.locked,
        }
    }

    fn hand_for(&self, seat: usize) -> HandUpdate {
        match &self.game {
            Some(g) => HandUpdate {
                hand: g.hand(seat).to_vec(),
                legal: g.legal_cards(seat),
            },
            None => HandUpdate {
                hand: Vec::new(),
                legal: Vec::new(),
            },
        }
    }

    /// Sends one message to every connected player.
    pub fn broadcast(&self, msg: &ServerMessage) {
        for p in &self.players {
            if let Some(tx) = &p.sender {
                let _ = tx.send(msg.clone());
            }
        }
    }

    /// Personalised `room:state` followed by a private `hand:update` for each connected player.
    pub fn broadcast_state(&self) {
        for (seat, p) in self.players.iter().enumerate() {
            if let Some(tx) = &p.sender {
                let _ = tx.send(ServerMessage::RoomState(self.view_for(&p.guest_id)));
                let _ = tx.send(ServerMessage::HandUpdate(self.hand_for(seat)));
            }
        }
    }

    // ----- timers ------------------------------------------------------------

    pub fn turn_key(&self) -> Option<TurnKey> {
        let seat = self.current_turn_seat()?;
        Some(TurnKey {
            seq: self.turn_seq,
            seat,
            disconnected: !self.players[seat].connected,
            left: self.players[seat].left,
        })
    }

    /// Updates idle tracking: a room with no connected players starts its idle clock.
    pub fn refresh_idle(&mut self) {
        self.idle_since = if self.connected_count() == 0 {
            self.idle_since.or_else(|| Some(Instant::now()))
        } else {
            None
        };
    }

    pub fn idle_for(&self, now: Instant) -> Option<Duration> {
        self.idle_since.map(|t| now.duration_since(t))
    }
}

/// Rate limit: true (and records `now`) if at least `min` passed since `last`.
fn allow(last: &mut Option<Instant>, min: Duration) -> bool {
    let now = Instant::now();
    if last.is_some_and(|t| now.duration_since(t) < min) {
        return false;
    }
    *last = Some(now);
    true
}

fn engine_error(e: EngineError) -> ErrorPayload {
    let code = match e {
        EngineError::NotYourTurn => ErrorCode::NotYourTurn,
        EngineError::CardNotInHand
        | EngineError::MustFollowSuit
        | EngineError::MustLeadAceOfSpades => ErrorCode::IllegalCard,
        EngineError::BadPlayerCount | EngineError::RoundOver | EngineError::CannotTakeNow => {
            ErrorCode::BadRequest
        }
    };
    ErrorPayload::new(code, e.to_string())
}

/// Validates and trims a display name (1..=16 chars after trimming).
pub fn validate_name(raw: &str) -> Result<String, ErrorPayload> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > MAX_NAME_CHARS {
        return Err(ErrorPayload::new(
            ErrorCode::BadName,
            format!("name must be 1-{MAX_NAME_CHARS} characters"),
        ));
    }
    Ok(trimmed.to_string())
}

/// Random 6-character room code from the SPEC alphabet.
pub fn generate_code() -> String {
    let mut rng = rand::thread_rng();
    (0..CODE_LEN)
        .map(|_| CODE_ALPHABET[rng.gen_range(0..CODE_ALPHABET.len())] as char)
        .collect()
}


#[cfg(test)]
mod tests {
    use thulla_engine::Suit;
    use tokio::sync::mpsc::{self, UnboundedReceiver};

    use super::*;

    fn new_room() -> Room {
        Room::new("TEST01".into(), Arc::new(Vec::new()))
    }

    fn sounds_room() -> Room {
        let sounds = vec![
            SoundDef {
                id: "fahhh".into(),
                label: "FAHHH".into(),
                file: "/sounds/fahhh.mp3".into(),
                pack: Pack::Classic,
            },
            SoundDef {
                id: "tmkb".into(),
                label: "T.M.K.B.".into(),
                file: "/sounds/tmkb.mp3".into(),
                pack: Pack::Adult,
            },
        ];
        Room::new("TEST01".into(), Arc::new(sounds))
    }

    fn join(
        room: &mut Room,
        id: &str,
        name: &str,
    ) -> Result<UnboundedReceiver<ServerMessage>, ErrorPayload> {
        let (tx, rx) = mpsc::unbounded_channel();
        room.join(id, name, tx, Uuid::new_v4()).map(|()| rx)
    }

    /// Public id of the seat with this guest id.
    fn pid(room: &Room, guest: &str) -> String {
        room.players[room.index_of_guest(guest).expect("seated")].id.clone()
    }

    fn code(e: Result<(), ErrorPayload>) -> ErrorCode {
        e.expect_err("expected an error").code
    }

    fn join_n(room: &mut Room, n: usize) {
        for i in 0..n {
            join(room, &format!("g{i}"), &format!("P{i}")).unwrap();
        }
    }

    #[test]
    fn names_are_trimmed_and_limited() {
        assert_eq!(validate_name("  Asha  ").unwrap(), "Asha");
        assert_eq!(validate_name("   ").unwrap_err().code, ErrorCode::BadName);
        assert_eq!(
            validate_name(&"x".repeat(17)).unwrap_err().code,
            ErrorCode::BadName
        );
        assert!(validate_name(&"x".repeat(16)).is_ok());
    }

    #[test]
    fn first_joiner_is_host_and_duplicate_names_get_suffixes() {
        let mut room = new_room();
        join(&mut room, "a", "Asha").unwrap();
        join(&mut room, "b", "Asha").unwrap();
        join(&mut room, "c", "Asha").unwrap();
        assert_eq!(room.host_id(), pid(&room, "a"));
        let names: Vec<_> = room.players.iter().map(|p| p.name.clone()).collect();
        assert_eq!(names, ["Asha", "Asha 2", "Asha 3"]);
    }

    #[test]
    fn suffix_keeps_name_within_sixteen_chars() {
        let mut room = new_room();
        let long = "abcdefghijklmnop";
        join(&mut room, "a", long).unwrap();
        join(&mut room, "b", long).unwrap();
        assert_eq!(room.players[1].name, "abcdefghijklmn 2");
    }

    #[test]
    fn room_full_at_ten() {
        let mut room = new_room();
        join_n(&mut room, MAX_PLAYERS);
        assert_eq!(
            code(join(&mut room, "late", "Late").map(|_| ())),
            ErrorCode::RoomFull
        );
    }

    #[test]
    fn rejoin_keeps_seat_and_join_during_play_is_limited() {
        let mut room = new_room();
        join_n(&mut room, 3);
        let before = room.index_of_guest("g1");
        let (tx, _rx) = mpsc::unbounded_channel();
        room.mark_disconnected("g1", room.players[1].conn_id.unwrap());
        room.join("g1", "P1", tx, Uuid::new_v4()).unwrap();
        assert_eq!(room.index_of_guest("g1"), before);
        assert!(room.players[1].connected);

        room.start("g0", 7).unwrap();
        assert_eq!(room.status(), RoomStatus::Playing);
        assert_eq!(
            code(join(&mut room, "newcomer", "New").map(|_| ())),
            ErrorCode::GameInProgress
        );
        // Existing guest may still rejoin mid-game.
        assert!(join(&mut room, "g2", "P2").is_ok());
    }

    #[test]
    fn disconnect_only_applies_to_current_connection() {
        let mut room = new_room();
        join_n(&mut room, 1);
        let old = room.players[0].conn_id.unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        room.join("g0", "P0", tx, Uuid::new_v4()).unwrap(); // second tab takes over
        assert!(room.mark_disconnected("g0", old).is_none());
        assert!(room.players[0].connected);
    }

    #[test]
    fn chat_validation() {
        let mut room = new_room();
        join_n(&mut room, 3);
        assert_eq!(code(room.chat("g0", "   ")), ErrorCode::BadRequest);
        assert_eq!(code(room.chat("g0", &"x".repeat(201))), ErrorCode::BadRequest);
        assert_eq!(code(room.chat("nobody", "hi")), ErrorCode::BadRequest);
        assert!(room.chat("g0", &"😂".repeat(200)).is_ok());
        assert!(room.chat("g0", "  hi  ").is_ok());
    }

    #[test]
    fn kick_rules() {
        let mut room = new_room();
        join_n(&mut room, 4);
        let (g2, g3) = (pid(&room, "g2"), pid(&room, "g3"));
        assert_eq!(code(room.kick("g1", &g2).map(|_| ())), ErrorCode::NotHost);
        assert_eq!(code(room.kick("g0", &pid(&room, "g0")).map(|_| ())), ErrorCode::BadRequest);
        assert_eq!(code(room.kick("g0", "nobody").map(|_| ())), ErrorCode::BadRequest);
        // Guest ids are not player ids: kicking by guest id finds nobody.
        assert_eq!(code(room.kick("g0", "g3").map(|_| ())), ErrorCode::BadRequest);
        assert_eq!(room.kick("g0", &g3).unwrap(), "g3", "returns the removed guest id");
        assert_eq!(room.player_count(), 3);
        assert!(!room.has_player("g3"));

        room.start("g0", 1).unwrap();
        assert_eq!(code(room.kick("g0", &g2).map(|_| ())), ErrorCode::GameInProgress);
    }

    #[test]
    fn host_transfers_to_lowest_seat_connected_player() {
        let mut room = new_room();
        join_n(&mut room, 4);
        let host_conn = room.players[0].conn_id.unwrap();
        room.mark_disconnected("g0", host_conn);
        // g1 is also gone; the next connected seat is g2.
        let g1_conn = room.players[1].conn_id.unwrap();
        room.mark_disconnected("g1", g1_conn);
        assert!(room.transfer_host());
        assert_eq!(room.host_id(), pid(&room, "g2"));
        // Host transfer never picks a disconnected player.
        assert!(room
            .players
            .iter()
            .filter(|p| p.connected)
            .all(|p| p.guest_id != "g0"));
    }

    #[test]
    fn transfer_host_with_nobody_connected_keeps_host() {
        let mut room = new_room();
        join_n(&mut room, 2);
        room.mark_disconnected("g0", room.players[0].conn_id.unwrap());
        room.mark_disconnected("g1", room.players[1].conn_id.unwrap());
        assert!(!room.transfer_host());
        assert_eq!(room.host_id(), pid(&room, "g0"));
    }

    #[test]
    fn start_requires_host_and_three_players() {
        let mut room = new_room();
        join_n(&mut room, 2);
        assert_eq!(code(room.start("g0", 1)), ErrorCode::NotEnoughPlayers);
        join_n(&mut room, 3); // g0..g2 already exist; g3 is new
        join(&mut room, "g9", "Nine").unwrap();
        assert_eq!(code(room.start("g1", 1)), ErrorCode::NotHost);
        room.start("g0", 1).unwrap();
        assert_eq!(room.status(), RoomStatus::Playing);
        assert_eq!(code(room.start("g0", 2)), ErrorCode::GameInProgress);
    }

    #[test]
    fn settings_are_host_only_and_validated() {
        let mut room = new_room();
        join_n(&mut room, 3);
        let mut s = Settings::default();
        assert_eq!(code(room.set_settings("g1", s.clone())), ErrorCode::NotHost);
        s.turn_seconds = 10;
        assert_eq!(
            code(room.set_settings("g0", s.clone())),
            ErrorCode::BadRequest
        );
        s.turn_seconds = 30;
        s.target_points = 0;
        assert_eq!(
            code(room.set_settings("g0", s.clone())),
            ErrorCode::BadRequest
        );
        s.target_points = 9;
        room.set_settings("g0", s.clone()).unwrap();
        assert_eq!(room.settings.target_points, 9);
        room.start("g0", 3).unwrap();
        assert_eq!(code(room.set_settings("g0", s)), ErrorCode::GameInProgress);
    }

    #[test]
    fn play_rules_map_to_error_codes() {
        let mut room = new_room();
        join_n(&mut room, 3);
        assert_eq!(
            code(room.play(
                "g0",
                Card {
                    suit: Suit::S,
                    rank: 14,
                    deck: 0
                },
                None
            )),
            ErrorCode::BadRequest,
            "no round yet"
        );
        room.start("g0", 42).unwrap();
        let turn = room.current_turn_seat().unwrap();
        let other = (turn + 1) % 3;
        let turn_id = room.players[turn].guest_id.clone();
        let other_id = room.players[other].guest_id.clone();
        let some_card = room.game.as_ref().unwrap().hand(other)[0];
        assert_eq!(
            code(room.play(&other_id, some_card, None)),
            ErrorCode::NotYourTurn
        );
        let not_mine = Card {
            suit: Suit::C,
            rank: 2,
            deck: 9,
        };
        assert_eq!(
            code(room.play(&turn_id, not_mine, None)),
            ErrorCode::IllegalCard
        );
        let opener_card = room.auto_play_card(turn).unwrap();
        assert!(
            opener_card.is_ace_of_spades(),
            "opener must lead A of spades"
        );
        room.play(&turn_id, opener_card, None).unwrap();
        assert_eq!(room.current_turn_seat(), Some(other));
    }

    #[test]
    fn sound_only_attaches_to_thulla_from_the_player() {
        let mut room = sounds_room();
        assert_eq!(room.accepted_sound(Some("fahhh")), Some("fahhh".into()));
        assert_eq!(room.accepted_sound(Some("tmkb")), None, "adult pack gated");
        assert_eq!(room.accepted_sound(Some("nope")), None);
        assert_eq!(room.accepted_sound(None), None);
        room.settings.adult_sounds = true;
        assert_eq!(room.accepted_sound(Some("tmkb")), Some("tmkb".into()));
    }

    #[test]
    fn new_round_after_round_over_increments_round_and_keeps_totals() {
        let mut room = new_room();
        join_n(&mut room, 3);
        room.start("g0", 5).unwrap();
        room.players[0].total_penalty = 2;
        room.status = RoomStatus::RoundOver;
        room.start("g0", 6).unwrap();
        assert_eq!(room.round, 2);
        assert_eq!(room.players[0].total_penalty, 2);
        room.status = RoomStatus::GameOver;
        room.start("g0", 7).unwrap();
        assert_eq!(room.round, 1);
        assert_eq!(room.players[0].total_penalty, 0);
    }

    #[test]
    fn generated_codes_use_the_spec_alphabet() {
        for _ in 0..50 {
            let c = generate_code();
            assert_eq!(c.len(), 6);
            assert!(c.bytes().all(|b| CODE_ALPHABET.contains(&b)));
        }
    }

    #[test]
    fn stranded_host_is_recovered_when_someone_rejoins() {
        let mut room = new_room();
        join_n(&mut room, 3);
        room.mark_disconnected("g0", room.players[0].conn_id.unwrap());
        assert_eq!(room.host_id(), pid(&room, "g0"), "host is kept until the grace period");
        // g1 comes back while the host is still away: the host role moves to g1.
        join(&mut room, "g1", "P1").unwrap();
        assert_eq!(room.host_id(), pid(&room, "g1"));
        // The original host returning does not take the role back.
        join(&mut room, "g0", "P0").unwrap();
        assert_eq!(room.host_id(), pid(&room, "g1"));
    }

    #[test]
    fn kick_notifies_the_kicked_player_before_removing_them() {
        let mut room = new_room();
        let _host = join(&mut room, "g0", "P0").unwrap();
        let mut victim = join(&mut room, "g1", "P1").unwrap();
        join(&mut room, "g2", "P2").unwrap();
        let victim_pid = pid(&room, "g1");
        room.kick("g0", &victim_pid).unwrap();
        assert!(!room.has_player("g1"));
        match victim.try_recv() {
            Ok(ServerMessage::Error(e)) => {
                assert_eq!(e.code, ErrorCode::Kicked);
                assert_eq!(e.message, "You were removed by the host");
            }
            other => panic!("expected KICKED, got {other:?}"),
        }
    }

    #[test]
    fn only_the_latest_connection_is_active() {
        let mut room = new_room();
        let old = Uuid::new_v4();
        let new = Uuid::new_v4();
        let (tx, _rx1) = mpsc::unbounded_channel();
        room.join("g0", "P0", tx, old).unwrap();
        assert!(room.is_active_conn("g0", old));
        let (tx, _rx2) = mpsc::unbounded_channel();
        room.join("g0", "P0", tx, new).unwrap(); // second tab takes over
        assert!(room.is_active_conn("g0", new));
        assert!(!room.is_active_conn("g0", old));
        assert!(!room.is_active_conn("nobody", new));
    }

    fn c(suit: Suit, rank: u8) -> Card {
        Card { suit, rank, deck: 0 }
    }

    fn count_msgs(rx: &mut UnboundedReceiver<ServerMessage>) -> (usize, usize, usize) {
        let (mut chats, mut emojis, mut sounds) = (0, 0, 0);
        while let Ok(msg) = rx.try_recv() {
            match msg {
                ServerMessage::ChatMessage(_) => chats += 1,
                ServerMessage::Emoji(_) => emojis += 1,
                ServerMessage::SoundPlayed(_) => sounds += 1,
                _ => {}
            }
        }
        (chats, emojis, sounds)
    }

    #[test]
    fn chat_and_emoji_have_independent_rate_limits() {
        let mut room = new_room();
        let mut rx = join(&mut room, "g0", "P0").unwrap();
        join(&mut room, "g1", "P1").unwrap();
        room.emoji("g0", "😂").unwrap();
        room.chat("g0", "hi").unwrap(); // chat is not blocked by a recent emoji
        room.emoji("g0", "🔥").unwrap(); // inside 600 ms of the first emoji: dropped
        room.chat("g0", "again").unwrap(); // inside 600 ms of the chat: dropped
        assert_eq!(code(room.emoji("g0", "x")), ErrorCode::BadRequest);
        assert_eq!(count_msgs(&mut rx), (1, 1, 0));
    }

    #[test]
    fn sound_play_is_validated_and_rate_limited() {
        let mut room = sounds_room();
        let mut rx = join(&mut room, "g0", "P0").unwrap();
        join(&mut room, "g1", "P1").unwrap();
        assert_eq!(code(room.play_sound("g0", "nope")), ErrorCode::BadRequest);
        assert_eq!(code(room.play_sound("g0", "tmkb")), ErrorCode::BadRequest, "adult pack gated");
        room.play_sound("g0", "fahhh").unwrap();
        room.play_sound("g0", "fahhh").unwrap(); // inside 2 s: dropped
        assert_eq!(count_msgs(&mut rx), (0, 0, 1));
    }

    #[test]
    fn take_request_deny_and_accept() {
        let mut room = new_room();
        join_n(&mut room, 4);
        // Seat 0 leads H9; seat 1 plays off-suit S3 (thulla from the next seat), so seat 0
        // earns a take credit against seat 1. Seat 1 keeps cards so it stays in the round.
        room.status = RoomStatus::Playing;
        room.game = Some(Game::from_hands(
            vec![
                vec![c(Suit::H, 9), c(Suit::C, 2)],
                vec![c(Suit::S, 3), c(Suit::D, 7), c(Suit::D, 8)],
                vec![c(Suit::H, 4), c(Suit::C, 5)],
                vec![c(Suit::H, 6), c(Suit::C, 8)],
            ],
            vec![],
            &Settings::default(),
            1,
            0,
            false,
        ));
        let (t, n) = (0, 1);
        let (t_id, n_id) = (room.players[t].guest_id.clone(), room.players[n].guest_id.clone());
        room.play_seat(0, c(Suit::H, 9), None).unwrap();
        room.play_seat(1, c(Suit::S, 3), None).unwrap();
        assert_eq!(room.current_turn_seat(), Some(t));

        room.request_take(&t_id).unwrap();
        assert_eq!(room.take_request, Some((t, n)));
        assert_eq!(code(room.request_take(&t_id)), ErrorCode::BadRequest, "one pending at a time");
        assert_eq!(code(room.answer_take(&t_id, true)), ErrorCode::BadRequest);

        // Denied: the credit is forfeited, so asking again fails.
        room.answer_take(&n_id, false).unwrap();
        assert_eq!(room.take_request, None);
        assert_eq!(code(room.request_take(&t_id)), ErrorCode::BadRequest);

        // Earn a new credit: seat 0 leads clubs, seat 1 (no clubs) plays off-suit again.
        room.play_seat(t, c(Suit::C, 2), None).unwrap();
        room.play_seat(n, c(Suit::D, 7), None).unwrap();
        assert_eq!(room.current_turn_seat(), Some(t));
        let before = room.game.as_ref().unwrap().hand_len(t) + room.game.as_ref().unwrap().hand_len(n);

        room.request_take(&t_id).unwrap();
        room.answer_take(&n_id, true).unwrap();
        let g = room.game.as_ref().unwrap();
        assert!(g.is_out(n));
        assert_eq!(g.hand_len(n), 0);
        assert_eq!(g.hand_len(t), before);
        assert_eq!(room.current_turn_seat(), Some(t));
        // The credit was used up: no immediate second take.
        assert_eq!(code(room.request_take(&t_id)), ErrorCode::BadRequest);
    }

    #[test]
    fn view_never_leaks_guest_ids() {
        let mut room = new_room();
        join_n(&mut room, 3);
        // A guest id that equals another player's public id is just an unknown guest.
        let spoof = pid(&room, "g1");
        assert!(join(&mut room, &spoof, "Spoof").is_ok());
        assert_eq!(room.player_count(), 4, "spoof gets a seat of its own");
        assert_ne!(pid(&room, &spoof), pid(&room, "g1"));
        room.kick("g0", &pid(&room, &spoof)).unwrap();
        room.start("g0", 9).unwrap();
        let guests = ["g0", "g1", "g2"];
        for viewer in guests {
            let view = room.view_for(viewer);
            assert_eq!(view.you, pid(&room, viewer));
            assert_eq!(view.you.len(), PUBLIC_ID_LEN);
            assert!(!guests.contains(&view.you.as_str()));
            let json = serde_json::to_string(&view).unwrap();
            for guest in guests {
                assert!(!json.contains(&format!("\"{guest}\"")), "guest id {guest} leaked");
            }
        }
        let view = room.view_for("g0");
        assert!(view.players.iter().all(|p| !guests.contains(&p.id.as_str())));
        assert!(!guests.contains(&view.host_id.as_str()));
    }

    #[test]
    fn leave_in_lobby_removes_seat_and_passes_host() {
        let mut room = new_room();
        join_n(&mut room, 3);
        room.leave("g0").unwrap();
        assert!(!room.has_player("g0"));
        assert_eq!(room.player_count(), 2);
        assert_eq!(room.host_id(), pid(&room, "g1"));
        assert_eq!(code(room.leave("g0")), ErrorCode::BadRequest, "already gone");
    }

    #[test]
    fn leave_mid_round_marks_left_and_removes_at_round_end() {
        let mut room = new_room();
        join_n(&mut room, 5);
        room.start("g0", 11).unwrap();
        room.leave("g0").unwrap(); // the host leaves mid-round
        assert_ne!(room.host_id(), pid(&room, "g0"), "host passes at once");
        room.leave("g2").unwrap();
        let seat = room.index_of_guest("g2").unwrap();
        assert!(room.players[seat].left && !room.players[seat].connected);
        assert_eq!(room.player_count(), 5, "left seats stay while playing");
        assert_eq!(code(join(&mut room, "g2", "P2").map(|_| ())), ErrorCode::GameInProgress);
        room.finish_round();
        assert!(!room.has_player("g2"), "left seat removed when the round ends");
        assert!(!room.has_player("g0"), "left host removed too");
        assert_eq!(room.player_count(), 3);
        assert_eq!(room.status(), RoomStatus::RoundOver);
    }

    #[test]
    fn too_few_seats_after_round_end_is_game_over() {
        let mut room = new_room();
        join_n(&mut room, 3);
        room.start("g0", 12).unwrap();
        room.leave("g2").unwrap();
        room.finish_round();
        assert_eq!(room.player_count(), 2);
        assert_eq!(room.status(), RoomStatus::GameOver);
        assert_eq!(room.winner_id, Some(pid(&room, "g0")), "lowest total among the remaining");
    }

    #[test]
    fn lock_blocks_new_players_but_not_seated_ones_and_kick_bans() {
        let mut room = new_room();
        join_n(&mut room, 3);
        assert_eq!(code(room.set_locked("g1", true)), ErrorCode::NotHost);
        room.set_locked("g0", true).unwrap();
        assert!(room.locked());
        assert_eq!(
            code(join(&mut room, "newcomer", "New").map(|_| ())),
            ErrorCode::RoomLocked
        );
        assert!(join(&mut room, "g1", "P1").is_ok(), "seated players can always reconnect");
        room.set_locked("g0", false).unwrap();
        let victim = pid(&room, "g2");
        room.kick("g0", &victim).unwrap();
        assert_eq!(code(join(&mut room, "g2", "P2").map(|_| ())), ErrorCode::Kicked);
        assert_eq!(code(join(&mut room, "g2", "P2").map(|_| ())), ErrorCode::Kicked);
    }

    #[test]
    fn ghost_seats_are_removed_after_ttl_outside_play_only() {
        let ttl = Duration::from_secs(120);
        let mut room = new_room();
        join_n(&mut room, 3);
        room.mark_disconnected("g0", room.players[0].conn_id.unwrap());
        let early = Instant::now() + Duration::from_secs(60);
        assert!(room.sweep_ghosts(early, ttl).is_empty(), "not stale yet");
        let later = Instant::now() + ttl;
        assert_eq!(room.sweep_ghosts(later, ttl), vec!["g0".to_string()]);
        assert_eq!(room.player_count(), 2);
        assert_eq!(room.host_id(), pid(&room, "g1"), "ghost host passes on removal");

        let mut playing = new_room();
        join_n(&mut playing, 3);
        playing.start("g0", 4).unwrap();
        playing.mark_disconnected("g2", playing.players[2].conn_id.unwrap());
        assert!(playing.sweep_ghosts(later, ttl).is_empty(), "playing rooms keep ghosts");
        assert_eq!(playing.player_count(), 3);
    }

    #[test]
    fn take_from_a_player_who_left_mid_round_is_refused() {
        let mut room = new_room();
        join_n(&mut room, 4);
        room.status = RoomStatus::Playing;
        room.game = Some(Game::from_hands(
            vec![
                vec![c(Suit::H, 9), c(Suit::C, 2)],
                vec![c(Suit::S, 3), c(Suit::D, 7), c(Suit::D, 8)],
                vec![c(Suit::H, 4), c(Suit::C, 5)],
                vec![c(Suit::H, 6), c(Suit::C, 8)],
            ],
            vec![],
            &Settings::default(),
            1,
            0,
            false,
        ));
        let (t_id, n_id) = (room.players[0].guest_id.clone(), room.players[1].guest_id.clone());
        room.play_seat(0, c(Suit::H, 9), None).unwrap();
        room.play_seat(1, c(Suit::S, 3), None).unwrap();
        // Seat 1 is the take target, then leaves before answering.
        assert!(room.take_target(0).is_some());
        room.leave(&n_id).unwrap();
        assert_eq!(code(room.request_take(&t_id)), ErrorCode::BadRequest);
        assert_eq!(room.view_for(&t_id).can_take_from, None);
    }

    #[test]
    fn join_on_a_dead_room_is_room_not_found() {
        let mut room = new_room();
        join_n(&mut room, 1);
        room.dead = true;
        assert_eq!(
            code(join(&mut room, "late", "Late").map(|_| ())),
            ErrorCode::RoomNotFound
        );
        assert_eq!(code(join(&mut room, "g0", "P0").map(|_| ())), ErrorCode::RoomNotFound);
    }

    #[test]
    fn failed_join_leaves_the_seated_player_connected() {
        let mut room = new_room();
        join_n(&mut room, 3);
        room.set_locked("g0", true).unwrap();
        let conn = room.players[0].conn_id.expect("bound");
        assert_eq!(code(join(&mut room, "late", "Late").map(|_| ())), ErrorCode::RoomLocked);
        assert!(room.is_active_conn("g0", conn));
        assert!(room.players[0].connected);
    }

    #[test]
    fn host_pick_prefers_connected_then_not_left_then_any() {
        let mut room = new_room();
        join_n(&mut room, 4);
        let leaving = pid(&room, "g0");
        // Offline, not left: the first such seat wins over the left one.
        room.players[1].connected = false;
        room.players[2].connected = false;
        room.players[2].left = true;
        room.players[3].connected = false;
        assert_eq!(room.pick_host(&leaving), pid(&room, "g1"));
        // A connected seat (even if left) beats offline seats.
        room.players[2].connected = true;
        assert_eq!(room.pick_host(&leaving), pid(&room, "g2"));
        // Nobody connected and only left seats remain: any seat is still chosen.
        room.players[1].left = true;
        room.players[2].connected = false;
        room.players[3].left = true;
        assert_eq!(room.pick_host(&leaving), pid(&room, "g1"));
    }
}
