use serde::{Deserialize, Serialize};
use thulla_engine::{Card, TrickKind};

use crate::view::{RoomView, TrickPlay};

/// Server -> Client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    #[serde(rename = "room:state")]
    RoomState(RoomView),
    #[serde(rename = "hand:update")]
    HandUpdate(HandUpdate),
    #[serde(rename = "trick:resolved")]
    TrickResolved(TrickResolved),
    #[serde(rename = "error")]
    Error(ErrorPayload),
    #[serde(rename = "chat:message")]
    ChatMessage(ChatMessage),
    #[serde(rename = "emoji")]
    Emoji(EmojiSent),
    #[serde(rename = "sound:played")]
    SoundPlayed(SoundPlayed),
    /// Sent to the leaver right before their socket is unbound from the room.
    #[serde(rename = "room:left")]
    RoomLeft,
    #[serde(rename = "pong")]
    Pong,
}

/// `player_id` is a playerId; `at` is epoch milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessage {
    pub player_id: String,
    pub text: String,
    pub at: u64,
}

/// `player_id` is a playerId.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiSent {
    pub player_id: String,
    pub emoji: String,
}

/// `player_id` is a playerId; `sound_id` is a sound from the room's sounds list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPlayed {
    pub player_id: String,
    pub sound_id: String,
}

/// Private to one player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandUpdate {
    pub hand: Vec<Card>,
    pub legal: Vec<Card>,
}

/// `from_player` and `winner` are playerIds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrickResolved {
    pub kind: TrickKind,
    pub from_player: Option<String>,
    pub winner: String,
    pub sound_id: Option<String>,
    /// Every card of the finished trick in play order, so clients can animate the last one too.
    pub cards: Vec<TrickPlay>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    RoomNotFound,
    RoomFull,
    GameInProgress,
    BadName,
    NotHost,
    NotYourTurn,
    IllegalCard,
    NotEnoughPlayers,
    BadRequest,
    Kicked,
    OtherTab,
    RoomLocked,
    RateLimited,
    ServerFull,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: ErrorCode,
    pub message: String,
}

impl ErrorPayload {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        ErrorPayload {
            code,
            message: message.into(),
        }
    }
}
