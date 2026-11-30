use serde::{Deserialize, Serialize};

/// Rank of an ace (high).
pub const ACE: u8 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Suit {
    S,
    H,
    D,
    C,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::S, Suit::H, Suit::D, Suit::C];
}

/// A playing card. `deck` (0 or 1) distinguishes twin cards in a double deck.
/// Field order gives the derived ordering: suit, then rank, then deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub struct Card {
    pub suit: Suit,
    pub rank: u8,
    pub deck: u8,
}

impl Card {
    pub fn is_ace_of_spades(&self) -> bool {
        self.suit == Suit::S && self.rank == ACE
    }
}
