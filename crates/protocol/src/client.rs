use serde::{Deserialize, Serialize};
use thulla_engine::{Card, Settings};

/// Client -> Server. `{ "type": ..., "payload": ... }`; payload may be omitted or null for unit messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMessage {
    #[serde(rename = "room:join")]
    RoomJoin(RoomJoin),
    #[serde(rename = "room:settings")]
    RoomSettings(RoomSettings),
    #[serde(rename = "game:start")]
    GameStart,
    #[serde(rename = "game:play")]
    GamePlay(GamePlay),
    #[serde(rename = "room:kick")]
    RoomKick(RoomKick),
    #[serde(rename = "ping")]
    Ping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomJoin {
    pub code: String,
    pub name: String,
    pub guest_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSettings {
    pub settings: Settings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamePlay {
    pub card: Card,
    #[serde(default)]
    pub sound_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomKick {
    pub player_id: String,
}
