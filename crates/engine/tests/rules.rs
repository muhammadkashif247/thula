use thulla_engine::{Card, EngineError, Game, Settings, Suit, TrickKind};

fn c(suit: Suit, rank: u8) -> Card {
    Card {
        suit,
        rank,
        deck: 0,
    }
}

fn cd(suit: Suit, rank: u8, deck: u8) -> Card {
    Card { suit, rank, deck }
}

fn default_settings() -> Settings {
    Settings::default()
}

#[test]
fn deal_sizes_and_opener_for_all_player_counts() {
    for n in 3..=10 {
        let g = Game::new(n, &default_settings(), 42 + n as u64).unwrap();
        let expected = if n >= 7 { 104 } else { 52 };
        let total: usize = (0..n).map(|s| g.hand_len(s)).sum();
        assert_eq!(total, expected, "deal size for {n} players");
        assert_eq!(g.num_players(), n);
        assert!(!g.is_round_over());
        assert!(g.is_first_trick());
        assert_eq!(g.waste_len(), 0);

        for s in 0..n {
            let hand = g.hand(s);
            assert!(hand.windows(2).all(|w| w[0] <= w[1]), "hand sorted");
        }

        let opener = g.current_turn().expect("someone leads");
        let lowest = (0..n)
            .find(|&s| g.hand(s).iter().any(|c| c.is_ace_of_spades()))
            .unwrap();
        assert_eq!(opener, lowest, "lowest seat holding A-spades leads");

        let ace_count = g
            .hand(opener)
            .iter()
            .filter(|c| c.is_ace_of_spades())
            .count();
        let legal = g.legal_cards(opener);
        assert_eq!(legal.len(), ace_count);
        assert!(legal.iter().all(|c| c.is_ace_of_spades()));

        // Not your turn for anyone else.
        for s in (0..n).filter(|&s| s != opener) {
            assert!(g.legal_cards(s).is_empty());
        }
    }
}

#[test]
fn bad_player_count_rejected() {
    assert_eq!(
        Game::new(2, &default_settings(), 1).err(),
        Some(EngineError::BadPlayerCount)
    );
    assert_eq!(
        Game::new(11, &default_settings(), 1).err(),
        Some(EngineError::BadPlayerCount)
    );
}

#[test]
fn double_deck_setting_gives_104_cards() {
    let settings = Settings {
        double_deck: true,
        ..Settings::default()
    };
    let g = Game::new(3, &settings, 9).unwrap();
    let total: usize = (0..3).map(|s| g.hand_len(s)).sum();
    assert_eq!(total, 104);
}

#[test]
fn only_ace_of_spades_is_legal_first_and_turns_are_enforced() {
    let mut g = Game::new(4, &default_settings(), 5).unwrap();
    let opener = g.current_turn().unwrap();
    let other = (opener + 1) % 4;
    let non_ace = *g
        .hand(opener)
        .iter()
        .find(|c| !c.is_ace_of_spades())
        .unwrap();
    let ace = *g
        .hand(opener)
        .iter()
        .find(|c| c.is_ace_of_spades())
        .unwrap();

    assert_eq!(
        g.play(other, c(Suit::S, 2)).unwrap_err(),
        EngineError::NotYourTurn
    );
    assert_eq!(
        g.play(opener, non_ace).unwrap_err(),
        EngineError::MustLeadAceOfSpades
    );
    let out = g.play(opener, ace).unwrap();
    assert!(out.trick.is_none());
    assert_eq!(g.current_trick(), &[(opener, ace)]);
    assert_eq!(g.lead_suit(), Some(Suit::S));
}

#[test]
fn card_not_in_hand_rejected() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::H, 5)],
            vec![c(Suit::H, 8)],
            vec![c(Suit::D, 4)],
        ],
        vec![],
        &default_settings(),
        1,
        0,
        false,
    );
    assert_eq!(
        g.play(0, c(Suit::C, 3)).unwrap_err(),
        EngineError::CardNotInHand
    );
}

#[test]
fn follow_suit_enforced_and_normal_thulla_picks_up_and_leads() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::H, 5), c(Suit::C, 9)],
            vec![c(Suit::H, 8), c(Suit::S, 3)],
            vec![c(Suit::D, 4), c(Suit::S, 10)],
        ],
        vec![],
        &default_settings(),
        1,
        0,
        false,
    );
    g.play(0, c(Suit::H, 5)).unwrap();
    assert_eq!(
        g.play(1, c(Suit::S, 3)).unwrap_err(),
        EngineError::MustFollowSuit
    );
    g.play(1, c(Suit::H, 8)).unwrap();

    // Seat 2 has no hearts, so both of its cards are legal and off-suit.
    assert_eq!(g.legal_cards(2).len(), 2);
    assert!(g.would_be_thulla(2, c(Suit::D, 4)));
    assert!(g.would_be_thulla(2, c(Suit::S, 10)));
    assert!(!g.would_be_thulla(1, c(Suit::S, 3)), "seat 1 not on turn");

    let out = g.play(2, c(Suit::D, 4)).unwrap();
    let trick = out.trick.expect("thulla ends the trick");
    assert_eq!(trick.kind, TrickKind::Thulla);
    assert_eq!(trick.from, Some(2));
    assert_eq!(trick.winner, 1, "highest heart is seat 1's H8");
    assert_eq!(trick.cards.len(), 3);
    assert!(!out.round_over);
    assert!(out.got_away.is_empty());

    // Power holder picked up everything and leads next.
    assert_eq!(g.hand_len(1), 4);
    assert_eq!(g.current_turn(), Some(1));
    assert_eq!(g.waste_len(), 0);
    assert!(g.current_trick().is_empty());
}

#[test]
fn first_trick_thulla_does_not_end_and_all_cards_go_to_waste() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 14), c(Suit::C, 2)],
            vec![c(Suit::D, 5), c(Suit::H, 9)],
            vec![c(Suit::H, 3), c(Suit::C, 7)],
        ],
        vec![],
        &default_settings(),
        1,
        0,
        true,
    );
    assert_eq!(
        g.play(0, c(Suit::C, 2)).unwrap_err(),
        EngineError::MustLeadAceOfSpades
    );
    g.play(0, c(Suit::S, 14)).unwrap();

    // Thulla in the first trick: trick keeps going.
    let out = g.play(1, c(Suit::D, 5)).unwrap();
    assert!(out.trick.is_none());
    assert_eq!(g.current_turn(), Some(2));

    let out = g.play(2, c(Suit::H, 3)).unwrap();
    let trick = out.trick.expect("trick completes after all players play");
    assert_eq!(trick.kind, TrickKind::FirstTrick);
    assert_eq!(trick.winner, 0, "A-spades keeps the power");
    assert_eq!(g.waste_len(), 3);
    assert!(!g.is_first_trick());
    assert_eq!(g.current_turn(), Some(0));
    assert_eq!(g.hand_len(0), 1);
    assert_eq!(g.hand_len(1), 1);
    assert_eq!(g.hand_len(2), 1);
}

#[test]
fn clean_trick_goes_to_waste_and_power_holder_leads() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 5), c(Suit::C, 2)],
            vec![c(Suit::S, 9), c(Suit::H, 2)],
            vec![c(Suit::S, 3), c(Suit::D, 4)],
        ],
        vec![],
        &default_settings(),
        2,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    g.play(1, c(Suit::S, 9)).unwrap();
    let out = g.play(2, c(Suit::S, 3)).unwrap();
    let trick = out.trick.unwrap();
    assert_eq!(trick.kind, TrickKind::Clean);
    assert_eq!(trick.winner, 1);
    assert_eq!(g.waste_len(), 3);
    assert_eq!(g.current_turn(), Some(1));
    assert_eq!(g.hand_len(1), 1);
    assert!(out.got_away.is_empty());
}

#[test]
fn getting_away_passes_lead_clockwise_without_draw() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 5), c(Suit::H, 2)],
            vec![c(Suit::S, 9)],
            vec![c(Suit::S, 3), c(Suit::D, 4)],
        ],
        vec![c(Suit::C, 7), c(Suit::C, 8)],
        &default_settings(),
        3,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    g.play(1, c(Suit::S, 9)).unwrap();
    let out = g.play(2, c(Suit::S, 3)).unwrap();
    assert_eq!(out.got_away, vec![1]);
    assert_eq!(out.drew_from_waste, None);
    assert!(!out.round_over);
    assert!(g.is_out(1));
    assert_eq!(g.finish_order(), &[1]);
    assert_eq!(g.current_turn(), Some(2), "lead passes to next active seat");
}

#[test]
fn draw_rule_for_all_lets_winner_draw_from_waste() {
    let settings = Settings {
        draw_rule_for_all: true,
        ..Settings::default()
    };
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 5), c(Suit::H, 2)],
            vec![c(Suit::S, 9)],
            vec![c(Suit::S, 3), c(Suit::D, 4)],
        ],
        vec![c(Suit::C, 7), c(Suit::C, 8)],
        &settings,
        3,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    g.play(1, c(Suit::S, 9)).unwrap();
    let out = g.play(2, c(Suit::S, 3)).unwrap();
    assert_eq!(out.drew_from_waste, Some(1));
    assert!(out.got_away.is_empty());
    assert!(!g.is_out(1));
    assert_eq!(g.hand_len(1), 1);
    assert_eq!(g.current_turn(), Some(1));
    assert_eq!(g.waste_len(), 4);
}

#[test]
fn two_player_shootout_winner_draws_from_waste() {
    let mut g = Game::from_hands(
        vec![vec![c(Suit::S, 5)], vec![c(Suit::S, 9)]],
        vec![c(Suit::H, 7), c(Suit::D, 8)],
        &default_settings(),
        7,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    let out = g.play(1, c(Suit::S, 9)).unwrap();
    assert_eq!(out.drew_from_waste, Some(1));
    assert_eq!(out.got_away, vec![0]);
    assert!(out.round_over);
    assert!(g.is_round_over());
    assert_eq!(g.current_turn(), None);
    assert_eq!(g.finish_order(), &[0, 1]);
    assert_eq!(g.bhabhi(), Some(1));
    assert_eq!(g.hand_len(1), 1);
    assert_eq!(g.waste_len(), 3);
    assert_eq!(g.penalties(), vec![0, 3]);
}

#[test]
fn shootout_thulla_ends_round_with_thulla_player_winning() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 5), c(Suit::C, 2)],
            vec![c(Suit::H, 9), c(Suit::D, 4)],
        ],
        vec![],
        &default_settings(),
        0,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    assert!(g.would_be_thulla(1, c(Suit::H, 9)));
    let out = g.play(1, c(Suit::H, 9)).unwrap();

    assert!(out.round_over);
    assert_eq!(out.got_away, vec![1]);
    let trick = out.trick.unwrap();
    assert_eq!(trick.kind, TrickKind::Thulla);
    assert_eq!(trick.from, Some(1));
    assert_eq!(trick.winner, 0);
    assert_eq!(g.finish_order(), &[1, 0]);
    assert_eq!(g.bhabhi(), Some(0));
    assert_eq!(g.current_turn(), None);
    assert_eq!(g.hand_len(0), 3);
    assert_eq!(
        g.waste_len(),
        1,
        "thulla player's leftover cards are discarded"
    );
    assert_eq!(g.penalties(), vec![3, 0]);
    assert_eq!(
        g.play(0, c(Suit::C, 2)).unwrap_err(),
        EngineError::RoundOver
    );
}

#[test]
fn double_deck_power_tie_follows_first_card_wins() {
    let settings = Settings {
        double_deck: true,
        ..Settings::default()
    };
    let hands = || {
        vec![
            vec![cd(Suit::S, 10, 0), c(Suit::C, 2)],
            vec![cd(Suit::S, 10, 1), c(Suit::C, 3)],
        ]
    };

    let mut g = Game::from_hands(hands(), vec![], &settings, 0, 0, false);
    g.play(0, cd(Suit::S, 10, 0)).unwrap();
    let out = g.play(1, cd(Suit::S, 10, 1)).unwrap();
    assert_eq!(out.trick.unwrap().winner, 0, "first card wins keeps seat 0");
    assert_eq!(g.current_turn(), Some(0));

    let settings = Settings {
        double_deck: true,
        first_card_wins: false,
        ..Settings::default()
    };
    let mut g = Game::from_hands(hands(), vec![], &settings, 0, 0, false);
    g.play(0, cd(Suit::S, 10, 0)).unwrap();
    let out = g.play(1, cd(Suit::S, 10, 1)).unwrap();
    assert_eq!(out.trick.unwrap().winner, 1, "later card takes power");
    assert_eq!(g.current_turn(), Some(1));
}

#[test]
fn everyone_gets_away_last_power_holder_is_bhabhi() {
    // Three players: all get away on the same clean trick, power holder
    // (seat 1) has to be moved to the end and is the Bhabhi.
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 5)],
            vec![c(Suit::S, 9)],
            vec![c(Suit::S, 3)],
        ],
        vec![],
        &default_settings(),
        0,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    g.play(1, c(Suit::S, 9)).unwrap();
    let out = g.play(2, c(Suit::S, 3)).unwrap();
    assert!(out.round_over);
    assert_eq!(g.finish_order(), &[0, 2, 1]);
    assert_eq!(g.bhabhi(), Some(1));
    assert_eq!(g.penalties(), vec![0, 3, 1]);
}

#[test]
fn penalty_pattern_for_four_players() {
    let mut g = Game::from_hands(
        vec![
            vec![c(Suit::S, 5)],
            vec![c(Suit::S, 9)],
            vec![c(Suit::S, 3)],
            vec![c(Suit::S, 4)],
        ],
        vec![],
        &default_settings(),
        0,
        0,
        false,
    );
    g.play(0, c(Suit::S, 5)).unwrap();
    g.play(1, c(Suit::S, 9)).unwrap();
    g.play(2, c(Suit::S, 3)).unwrap();
    g.play(3, c(Suit::S, 4)).unwrap();
    assert!(g.is_round_over());
    // finish: 0, 2, 3, then Bhabhi 1 last => 0, 1, 2, 3 penalties by position.
    assert_eq!(g.finish_order(), &[0, 2, 3, 1]);
    assert_eq!(g.penalties(), vec![0, 3, 1, 2]);
}

#[test]
fn auto_play_picks_lowest_legal_card() {
    let g = Game::from_hands(
        vec![
            vec![c(Suit::C, 14), c(Suit::H, 9), c(Suit::H, 2)],
            vec![c(Suit::H, 3)],
        ],
        vec![],
        &default_settings(),
        0,
        0,
        false,
    );
    assert_eq!(g.auto_play_card(0), Some(c(Suit::H, 2)));
    assert_eq!(g.auto_play_card(1), None);
}

/// 4 seats. Seat 2 leads H9 and seat 3 plays S3 off-suit (a thulla from the next active
/// seat), so seat 2 earns a take credit against seat 3. Seat 2 leads again with turn.
fn thulla_credit_game() -> Game {
    let hands = vec![
        vec![c(Suit::C, 12), c(Suit::H, 4), c(Suit::D, 9)],
        vec![c(Suit::C, 5), c(Suit::H, 5)],
        vec![c(Suit::H, 9), c(Suit::C, 2)],
        vec![c(Suit::S, 3), c(Suit::C, 8), c(Suit::D, 3)],
    ];
    let mut g = Game::from_hands(hands, vec![], &default_settings(), 1, 2, false);
    g.play(2, c(Suit::H, 9)).unwrap();
    let out = g.play(3, c(Suit::S, 3)).unwrap();
    assert_eq!(out.trick.unwrap().kind, TrickKind::Thulla);
    assert_eq!(g.current_turn(), Some(2));
    g
}

#[test]
fn take_needs_a_credit() {
    let hands = vec![
        vec![c(Suit::H, 5), c(Suit::C, 2)],
        vec![c(Suit::H, 7), c(Suit::C, 3)],
        vec![c(Suit::H, 9), c(Suit::C, 4)],
    ];
    let mut g = Game::from_hands(hands, vec![], &default_settings(), 1, 0, false);
    assert_eq!(g.take_target(0), None, "no credit yet");
    assert_eq!(g.take_cards(0), Err(EngineError::CannotTakeNow));
}

#[test]
fn credit_from_a_player_who_is_not_next_does_nothing() {
    // Seat 0 leads H9, seat 1 follows, seat 2 plays off-suit S3. Seat 2 is not seat 0's next
    // active player (seat 1 is), so seat 0 earns no credit.
    let hands = vec![
        vec![c(Suit::H, 9), c(Suit::C, 2)],
        vec![c(Suit::H, 4), c(Suit::D, 5)],
        vec![c(Suit::S, 3), c(Suit::D, 7)],
        vec![c(Suit::H, 6), c(Suit::C, 8)],
    ];
    let mut g = Game::from_hands(hands, vec![], &default_settings(), 1, 0, false);
    g.play(0, c(Suit::H, 9)).unwrap();
    g.play(1, c(Suit::H, 4)).unwrap();
    let out = g.play(2, c(Suit::S, 3)).unwrap();
    assert_eq!(out.trick.unwrap().winner, 0);
    assert_eq!(g.current_turn(), Some(0));
    assert_eq!(g.take_target(0), None);
}

#[test]
fn take_cards_moves_next_hand_and_giver_gets_away() {
    let mut g = thulla_credit_game();
    assert_eq!(g.take_target(2), Some(3));
    let out = g.take_cards(2).unwrap();
    assert_eq!(out.got_away, vec![3]);
    assert!(g.is_out(3));
    assert_eq!(g.hand_len(3), 0);
    assert_eq!(g.hand_len(2), 5);
    assert_eq!(g.current_turn(), Some(2), "taker still leads");
    assert_eq!(g.finish_order(), &[3]);
    assert!(!g.is_round_over());
}

#[test]
fn take_credit_is_consumed_by_a_take() {
    let mut g = thulla_credit_game();
    g.take_cards(2).unwrap();
    assert_eq!(g.take_target(2), None);
    assert_eq!(g.take_cards(2), Err(EngineError::CannotTakeNow));
}

#[test]
fn forfeit_clears_the_credit() {
    let mut g = thulla_credit_game();
    assert_eq!(g.take_target(2), Some(3));
    g.forfeit_take(2);
    assert_eq!(g.take_target(2), None);
    assert_eq!(g.take_cards(2), Err(EngineError::CannotTakeNow));
}

#[test]
fn take_cards_not_allowed_on_opening_or_off_turn() {
    let hands = vec![vec![c(Suit::S, 14), c(Suit::H, 3)], vec![c(Suit::S, 2)], vec![c(Suit::S, 3)]];
    let mut g = Game::from_hands(hands, vec![], &default_settings(), 1, 0, true);
    assert_eq!(g.take_cards(0), Err(EngineError::CannotTakeNow), "opening trick");
    assert_eq!(g.take_cards(1), Err(EngineError::NotYourTurn));
}

#[test]
fn take_cards_mid_trick_shrinks_the_trick() {
    // Seat 2 holds a credit against seat 3. Seat 0 leads a clean heart trick, then seat 2 is on
    // turn mid-trick and takes seat 3's last card; a clean trick then needs only 3 cards.
    let mut g = thulla_credit_game();
    g.play(2, c(Suit::C, 2)).unwrap();
    g.play(3, c(Suit::C, 8)).unwrap();
    g.play(0, c(Suit::C, 12)).unwrap();
    g.play(1, c(Suit::C, 5)).unwrap();
    assert_eq!(g.current_turn(), Some(0), "queen of clubs wins the trick");
    g.play(0, c(Suit::H, 4)).unwrap();
    g.play(1, c(Suit::H, 5)).unwrap();
    assert_eq!(g.current_turn(), Some(2));
    assert_eq!(g.take_target(2), Some(3), "mid-trick, on own turn");
    g.take_cards(2).unwrap();
    assert_eq!(g.current_turn(), Some(2), "still the taker's turn");
    assert_eq!(g.hand_len(2), 3);
    let out = g.play(2, c(Suit::H, 9)).unwrap();
    let trick = out.trick.expect("trick resolves with 3 cards");
    assert_eq!(trick.kind, TrickKind::Clean);
    assert_eq!(trick.winner, 2);
}

#[test]
fn take_target_refused_once_target_has_played_in_trick() {
    // Seat 2 (C) earns a credit against seat 0 (A): A plays off-suit on C's heart lead.
    // A then wins a diamond trick (B's off-suit thulla gives A the credit against B) and leads.
    // On C's turn A has already played this trick, so C may not take A's hand.
    let hands = vec![
        vec![c(Suit::S, 3), c(Suit::D, 9)],
        vec![c(Suit::H, 4), c(Suit::C, 5), c(Suit::H, 7)],
        vec![c(Suit::H, 9), c(Suit::C, 2), c(Suit::D, 5)],
    ];
    let mut g = Game::from_hands(hands, vec![], &default_settings(), 1, 2, false);
    g.play(2, c(Suit::H, 9)).unwrap();
    let out = g.play(0, c(Suit::S, 3)).unwrap();
    assert_eq!(out.trick.unwrap().kind, TrickKind::Thulla);
    assert_eq!(g.current_turn(), Some(2));
    assert_eq!(g.take_target(2), Some(0), "credit against seat 0 is earned");

    g.play(2, c(Suit::D, 5)).unwrap();
    g.play(0, c(Suit::D, 9)).unwrap();
    let out = g.play(1, c(Suit::H, 4)).unwrap();
    assert_eq!(out.trick.unwrap().kind, TrickKind::Thulla);
    assert_eq!(g.current_turn(), Some(0));

    g.play(0, c(Suit::H, 4)).unwrap();
    g.play(1, c(Suit::H, 7)).unwrap();
    assert_eq!(g.current_turn(), Some(2));
    assert_eq!(g.take_target(2), None, "A already played in this trick");
    assert_eq!(g.take_cards(2), Err(EngineError::CannotTakeNow));
}

#[test]
fn take_cards_leaving_one_player_makes_taker_bhabhi() {
    // Seats 0,1,2 active. Seat 0 takes a credit from seat 1 (off-suit S3). Seat 2 then empties
    // on a clean trick led by seat 0, leaving seats 0 and 1. Seat 0 takes seat 1's last card.
    let hands = vec![
        vec![c(Suit::H, 9), c(Suit::D, 12), c(Suit::C, 2)],
        vec![c(Suit::S, 3), c(Suit::D, 7), c(Suit::S, 6)],
        vec![c(Suit::D, 4)],
    ];
    let mut g = Game::from_hands(hands, vec![], &default_settings(), 1, 0, false);
    g.play(0, c(Suit::H, 9)).unwrap();
    g.play(1, c(Suit::S, 3)).unwrap();
    g.play(0, c(Suit::D, 12)).unwrap();
    g.play(1, c(Suit::D, 7)).unwrap();
    let out = g.play(2, c(Suit::D, 4)).unwrap();
    assert!(g.is_out(2), "seat 2 emptied on a clean trick");
    assert!(out.trick.is_some());
    assert_eq!(g.current_turn(), Some(0));

    let out = g.take_cards(0).unwrap();
    assert!(out.round_over);
    assert_eq!(g.bhabhi(), Some(0));
    assert_eq!(g.finish_order(), &[2, 1, 0]);
}
