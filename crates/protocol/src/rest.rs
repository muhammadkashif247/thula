use serde::{Deserialize, Serialize};

use crate::view::RoomStatus;

/// Section 6: entry of `config/sounds.json`, served by `GET /api/sounds`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundDef {
    pub id: String,
    pub label: String,
    pub file: String,
    pub pack: Pack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pack {
    Classic,
    Adult,
}

/// `GET /api/rooms/:code`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomExistsResponse {
    pub exists: bool,
    pub player_count: usize,
    pub status: RoomStatus,
    pub locked: bool,
}

/// `POST /api/rooms`
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateRoomResponse {
    pub code: String,
}
