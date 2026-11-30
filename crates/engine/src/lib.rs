//! Pure rules engine for Thulla (Bhabhi). No I/O, no async.

mod card;
mod game;

pub use card::{Card, Suit, ACE};
pub use game::{EngineError, Game, PlayOutcome, Settings, TrickKind, TrickResult};
