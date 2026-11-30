use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::card::{Card, Suit, ACE};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub turn_seconds: u8,
    pub target_points: u8,
    pub double_deck: bool,
    pub first_card_wins: bool,
    pub draw_rule_for_all: bool,
    pub adult_sounds: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            turn_seconds: 15,
            target_points: 6,
            double_deck: false,
            first_card_wins: true,
            draw_rule_for_all: false,
            adult_sounds: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TrickKind {
    Clean,
    Thulla,
    FirstTrick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrickResult {
    pub kind: TrickKind,
    pub from: Option<usize>,
    pub winner: usize,
    pub cards: Vec<(usize, Card)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayOutcome {
    pub trick: Option<TrickResult>,
    pub got_away: Vec<usize>,
    pub drew_from_waste: Option<usize>,
    pub round_over: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EngineError {
    #[error("bad player count")]
    BadPlayerCount,
    #[error("not your turn")]
    NotYourTurn,
    #[error("card not in hand")]
    CardNotInHand,
    #[error("must follow suit")]
    MustFollowSuit,
    #[error("must lead ace of spades")]
    MustLeadAceOfSpades,
    #[error("round is over")]
    RoundOver,
    #[error("cards can only be taken by the leader before a trick")]
    CannotTakeNow,
}

/// One round of Thulla.
#[derive(Clone)]
pub struct Game {
    n: usize,
    settings: Settings,
    rng: StdRng,
    hands: Vec<Vec<Card>>,
    /// Seat has finished the round (got away, or is the Bhabhi).
    out: Vec<bool>,
    finish: Vec<usize>,
    waste: Vec<Card>,
    trick: Vec<(usize, Card)>,
    /// Seat that led the current trick.
    leader: usize,
    turn: Option<usize>,
    /// Number of active players when the current trick started.
    trick_start_active: usize,
    first_trick: bool,
    round_over: bool,
    bhabhi: Option<usize>,
    /// Per seat: the thulla player whose off-suit play earned this seat a take against them.
    take_credit: Vec<Option<usize>>,
}

impl Game {
    pub fn new(num_players: usize, settings: &Settings, seed: u64) -> Result<Game, EngineError> {
        if !(3..=10).contains(&num_players) {
            return Err(EngineError::BadPlayerCount);
        }
        let n = num_players;
        let copies: u8 = if n >= 7 || settings.double_deck { 2 } else { 1 };
        let mut deck = Vec::with_capacity(52 * usize::from(copies));
        for d in 0..copies {
            for suit in Suit::ALL {
                for rank in 2..=ACE {
                    deck.push(Card {
                        suit,
                        rank,
                        deck: d,
                    });
                }
            }
        }
        let mut rng = StdRng::seed_from_u64(seed);
        deck.shuffle(&mut rng);
        let mut hands: Vec<Vec<Card>> = vec![Vec::new(); n];
        for (i, card) in deck.into_iter().enumerate() {
            hands[i % n].push(card);
        }
        for hand in &mut hands {
            hand.sort();
        }
        let opener = (0..n)
            .find(|&s| hands[s].iter().any(Card::is_ace_of_spades))
            .expect("deck always contains the ace of spades");
        Ok(Game {
            n,
            settings: settings.clone(),
            rng,
            hands,
            out: vec![false; n],
            finish: Vec::new(),
            waste: Vec::new(),
            trick: Vec::new(),
            leader: opener,
            turn: Some(opener),
            trick_start_active: n,
            first_trick: true,
            round_over: false,
            bhabhi: None,
            take_credit: vec![None; n],
        })
    }

    /// Test-only constructor for a fixed mid-round position. Seats with empty
    /// hands start out (appended to finish order in seat order).
    #[doc(hidden)]
    pub fn from_hands(
        mut hands: Vec<Vec<Card>>,
        waste: Vec<Card>,
        settings: &Settings,
        seed: u64,
        leader: usize,
        first_trick: bool,
    ) -> Game {
        let n = hands.len();
        for hand in &mut hands {
            hand.sort();
        }
        let out: Vec<bool> = hands.iter().map(Vec::is_empty).collect();
        let finish: Vec<usize> = (0..n).filter(|&s| out[s]).collect();
        let active = n - finish.len();
        Game {
            n,
            settings: settings.clone(),
            rng: StdRng::seed_from_u64(seed),
            hands,
            out,
            finish,
            waste,
            trick: Vec::new(),
            leader,
            turn: Some(leader),
            trick_start_active: active,
            first_trick,
            round_over: false,
            bhabhi: None,
            take_credit: vec![None; n],
        }
    }

    pub fn num_players(&self) -> usize {
        self.n
    }

    pub fn current_turn(&self) -> Option<usize> {
        self.turn
    }

    pub fn hand(&self, seat: usize) -> &[Card] {
        self.hands.get(seat).map(Vec::as_slice).unwrap_or(&[])
    }

    pub fn hand_len(&self, seat: usize) -> usize {
        self.hand(seat).len()
    }

    pub fn legal_cards(&self, seat: usize) -> Vec<Card> {
        if self.round_over || self.turn != Some(seat) {
            return Vec::new();
        }
        let hand = &self.hands[seat];
        match self.lead_suit() {
            None if self.first_trick => hand
                .iter()
                .copied()
                .filter(Card::is_ace_of_spades)
                .collect(),
            None => hand.clone(),
            Some(lead) => {
                if hand.iter().any(|c| c.suit == lead) {
                    hand.iter().copied().filter(|c| c.suit == lead).collect()
                } else {
                    hand.clone()
                }
            }
        }
    }

    /// Lowest legal card: rank, then suit (S,H,D,C), then deck.
    pub fn auto_play_card(&self, seat: usize) -> Option<Card> {
        self.legal_cards(seat)
            .into_iter()
            .min_by_key(|c| (c.rank, c.suit, c.deck))
    }

    pub fn play(&mut self, seat: usize, card: Card) -> Result<PlayOutcome, EngineError> {
        if self.round_over {
            return Err(EngineError::RoundOver);
        }
        if self.turn != Some(seat) {
            return Err(EngineError::NotYourTurn);
        }
        let idx = self.hands[seat]
            .iter()
            .position(|c| *c == card)
            .ok_or(EngineError::CardNotInHand)?;
        let lead = self.lead_suit();
        match lead {
            None => {
                if self.first_trick && !card.is_ace_of_spades() {
                    return Err(EngineError::MustLeadAceOfSpades);
                }
            }
            Some(lead) => {
                if card.suit != lead && self.hands[seat].iter().any(|c| c.suit == lead) {
                    return Err(EngineError::MustFollowSuit);
                }
            }
        }
        let thulla = lead.is_some_and(|l| card.suit != l);

        self.hands[seat].remove(idx);
        self.trick.push((seat, card));
        let mut outcome = PlayOutcome {
            trick: None,
            got_away: Vec::new(),
            drew_from_waste: None,
            round_over: false,
        };

        let resolved = if thulla && !self.first_trick {
            let power = self.power_holder();
            if self.trick_start_active == 2 {
                // Shootout: the thulla player gets away, the other is the Bhabhi.
                let result = self.take_trick_into_hand(power, TrickKind::Thulla, Some(seat));
                let rest = std::mem::take(&mut self.hands[seat]);
                self.waste.extend(rest);
                self.out[seat] = true;
                self.finish.push(seat);
                self.out[power] = true;
                self.finish.push(power);
                self.bhabhi = Some(power);
                self.round_over = true;
                self.turn = None;
                outcome.trick = Some(result);
                outcome.got_away = vec![seat];
                outcome.round_over = true;
                return Ok(outcome);
            }
            let result = self.take_trick_into_hand(power, TrickKind::Thulla, Some(seat));
            // The thulla player is the power holder's next active seat: the power holder earns a take.
            if self.next_active(power) == seat {
                self.take_credit[power] = Some(seat);
            }
            Some(result)
        } else if self.trick.len() == self.trick_start_active {
            let power = self.power_holder();
            let kind = if self.first_trick {
                TrickKind::FirstTrick
            } else {
                TrickKind::Clean
            };
            Some(self.sweep_trick_to_waste(power, kind))
        } else {
            None
        };

        let Some(result) = resolved else {
            self.turn = Some(self.next_active(seat));
            return Ok(outcome);
        };
        let winner = result.winner;
        outcome.trick = Some(result);
        self.settle(winner, &mut outcome);
        Ok(outcome)
    }

    /// Seat whose cards `seat` may take right now: the next active player, if `seat` holds
    /// a take credit against them. Only on your own turn, never during the opening trick.
    pub fn take_target(&self, seat: usize) -> Option<usize> {
        if self.round_over || self.first_trick || self.turn != Some(seat) {
            return None;
        }
        let target = self.next_active(seat);
        let credited = self.take_credit[seat]? == target;
        let played = self.trick.iter().any(|&(s, _)| s == target);
        (target != seat && credited && !self.out[target] && !played).then_some(target)
    }

    /// Clears `seat`'s take credit (used when its take request is denied).
    pub fn forfeit_take(&mut self, seat: usize) {
        self.take_credit[seat] = None;
    }

    /// "Take cards": the turn player takes the next active player's whole hand; that player
    /// gets away. It is still the taker's turn. If only the taker is left, they are the Bhabhi.
    /// Uses up the taker's credit.
    pub fn take_cards(&mut self, seat: usize) -> Result<PlayOutcome, EngineError> {
        if self.round_over {
            return Err(EngineError::RoundOver);
        }
        if self.turn != Some(seat) {
            return Err(EngineError::NotYourTurn);
        }
        let target = self.take_target(seat).ok_or(EngineError::CannotTakeNow)?;
        self.take_credit[seat] = None;
        let cards = std::mem::take(&mut self.hands[target]);
        self.hands[seat].extend(cards);
        self.hands[seat].sort();
        self.out[target] = true;
        self.finish.push(target);
        let mut outcome = PlayOutcome {
            trick: None,
            got_away: vec![target],
            drew_from_waste: None,
            round_over: false,
        };
        let active = self.out.iter().filter(|o| !**o).count();
        if active <= 1 {
            self.out[seat] = true;
            self.finish.push(seat);
            self.bhabhi = Some(seat);
            self.round_over = true;
            self.turn = None;
            outcome.round_over = true;
        } else if self.trick.is_empty() {
            self.trick_start_active = active;
        } else {
            // They left mid-trick before playing (take_target forbids a target who already
            // played): one fewer card ends a clean trick.
            self.trick_start_active -= 1;
        }
        Ok(outcome)
    }

    pub fn lead_suit(&self) -> Option<Suit> {
        self.trick.first().map(|(_, c)| c.suit)
    }

    pub fn current_trick(&self) -> &[(usize, Card)] {
        &self.trick
    }

    pub fn waste_len(&self) -> usize {
        self.waste.len()
    }

    pub fn is_first_trick(&self) -> bool {
        self.first_trick
    }

    pub fn is_out(&self, seat: usize) -> bool {
        self.out.get(seat).copied().unwrap_or(false)
    }

    pub fn is_round_over(&self) -> bool {
        self.round_over
    }

    pub fn finish_order(&self) -> &[usize] {
        &self.finish
    }

    pub fn bhabhi(&self) -> Option<usize> {
        self.bhabhi
    }

    /// Penalties per seat; all zero until the round is over.
    pub fn penalties(&self) -> Vec<u8> {
        let mut p = vec![0u8; self.n];
        if !self.round_over {
            return p;
        }
        let last = self.finish.len().saturating_sub(1);
        for (pos, &seat) in self.finish.iter().enumerate() {
            p[seat] = if pos == last {
                3
            } else if pos == 0 {
                0
            } else if pos == 1 {
                1
            } else {
                2
            };
        }
        p
    }

    pub fn would_be_thulla(&self, seat: usize, card: Card) -> bool {
        match self.lead_suit() {
            None => false,
            Some(lead) => card.suit != lead && self.legal_cards(seat).contains(&card),
        }
    }

    // ----- internals -------------------------------------------------------

    fn next_active(&self, from: usize) -> usize {
        (1..=self.n)
            .map(|k| (from + k) % self.n)
            .find(|&s| !self.out[s])
            .unwrap_or(from)
    }

    /// Seat with the highest lead-suit card in the current trick.
    fn power_holder(&self) -> usize {
        let (mut best_seat, mut best) = self.trick[0];
        let lead = best.suit;
        for &(seat, card) in &self.trick[1..] {
            if card.suit != lead {
                continue;
            }
            if card.rank > best.rank || (card.rank == best.rank && !self.settings.first_card_wins) {
                best_seat = seat;
                best = card;
            }
        }
        best_seat
    }

    fn take_trick_into_hand(
        &mut self,
        winner: usize,
        kind: TrickKind,
        from: Option<usize>,
    ) -> TrickResult {
        let cards = std::mem::take(&mut self.trick);
        self.hands[winner].extend(cards.iter().map(|&(_, c)| c));
        self.hands[winner].sort();
        TrickResult {
            kind,
            from,
            winner,
            cards,
        }
    }

    fn sweep_trick_to_waste(&mut self, winner: usize, kind: TrickKind) -> TrickResult {
        let cards = std::mem::take(&mut self.trick);
        self.waste.extend(cards.iter().map(|&(_, c)| c));
        TrickResult {
            kind,
            from: None,
            winner,
            cards,
        }
    }

    /// Called after a trick resolves: getting-away checks, round end, next lead.
    fn settle(&mut self, winner: usize, outcome: &mut PlayOutcome) {
        self.first_trick = false;
        self.trick.clear();
        let start = self.leader;
        let draw_allowed = self.trick_start_active == 2 || self.settings.draw_rule_for_all;

        for k in 0..self.n {
            let seat = (start + k) % self.n;
            if self.out[seat] || !self.hands[seat].is_empty() {
                continue;
            }
            if seat == winner && draw_allowed && !self.waste.is_empty() {
                let i = self.rng.gen_range(0..self.waste.len());
                let card = self.waste.remove(i);
                self.hands[seat].push(card);
                self.hands[seat].sort();
                outcome.drew_from_waste = Some(seat);
                continue;
            }
            self.out[seat] = true;
            self.finish.push(seat);
            outcome.got_away.push(seat);
        }

        let remaining: Vec<usize> = (0..self.n).filter(|&s| !self.out[s]).collect();
        if remaining.len() <= 1 {
            if let Some(&last) = remaining.first() {
                self.out[last] = true;
                self.finish.push(last);
                self.bhabhi = Some(last);
            } else {
                // Everyone got away: the last power holder is the Bhabhi.
                self.finish.retain(|&s| s != winner);
                self.finish.push(winner);
                self.bhabhi = Some(winner);
            }
            self.round_over = true;
            self.turn = None;
            outcome.round_over = true;
        } else {
            let next = if self.out[winner] {
                self.next_active(winner)
            } else {
                winner
            };
            self.leader = next;
            self.turn = Some(next);
            self.trick_start_active = remaining.len();
        }
    }
}
