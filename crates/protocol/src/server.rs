use serde::{Deserialize, Serialize};
use thulla_engine::{Card, TrickKind};

use crate::view::RoomView;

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
    #[serde(rename = "pong")]
    Pong,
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
