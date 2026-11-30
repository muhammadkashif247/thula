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
    /// Leader asks to take the next player's cards before a trick.
    #[serde(rename = "take:request")]
    TakeRequest,
    /// The asked player accepts or denies.
    #[serde(rename = "take:answer")]
    TakeAnswer(TakeAnswer),
    /// In-room chat line (trimmed, 1..=200 chars).
    #[serde(rename = "chat:send")]
    ChatSend(ChatSend),
    /// Emoji reaction from the fixed set (see server `EMOJI_REACTIONS`).
    #[serde(rename = "emoji:send")]
    EmojiSend(EmojiSend),
    /// Play a soundboard clip by id.
    #[serde(rename = "sound:play")]
    SoundPlay(SoundPlay),
    /// Leave the room for good (seat removed, or left-while-playing).
    #[serde(rename = "room:leave")]
    RoomLeave,
    /// Host-only: lock or unlock the room against new players.
    #[serde(rename = "room:lock")]
    RoomLock(RoomLock),
    #[serde(rename = "ping")]
    Ping,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomLock {
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSend {
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiSend {
    pub emoji: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundPlay {
    pub sound_id: String,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TakeAnswer {
    pub accept: bool,
}
