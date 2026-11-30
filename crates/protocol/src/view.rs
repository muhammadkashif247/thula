use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thulla_engine::{Card, Settings, Suit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoomStatus {
    Lobby,
    Playing,
    RoundOver,
    GameOver,
}

/// Personalised room snapshot (`room:state`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub code: String,
    /// The receiving client's own playerId.
    pub you: String,
    pub host_id: String,
    pub status: RoomStatus,
    pub settings: Settings,
    pub round: u32,
    pub players: Vec<PlayerView>,
    pub turn_player_id: Option<String>,
    /// Epoch milliseconds.
    pub turn_deadline: Option<u64>,
    pub lead_suit: Option<Suit>,
    pub trick: Vec<TrickPlay>,
    pub waste_count: usize,
    pub is_first_trick: bool,
    pub last_round: Option<LastRound>,
    /// Set when gameOver: lowest total.
    pub winner_id: Option<String>,
    /// A pending "take cards" request: `from` asks to take `to`'s cards.
    pub take_request: Option<TakeRequestView>,
    /// playerId whose cards the viewer may ask to take right now, if any.
    pub can_take_from: Option<String>,
    /// Host locked the room: new players cannot join.
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeRequestView {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerView {
    pub id: String,
    pub name: String,
    pub seat: usize,
    pub connected: bool,
    pub card_count: usize,
    pub out: bool,
    pub total_penalty: u32,
    /// Left mid-round; seat kept until the round ends.
    pub left: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrickPlay {
    pub player_id: String,
    pub card: Card,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastRound {
    pub finish_order: Vec<String>,
    pub bhabhi_id: String,
    /// Keyed by playerId.
    pub penalties: BTreeMap<String, u8>,
}
