use proptest::prelude::*;
use rand::{rngs::StdRng, Rng, SeedableRng};
use thulla_engine::{Game, Settings};

const MAX_PLAYS: usize = 5_000;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// Plays one random round to completion with random legal cards and checks
    /// the core invariants: termination, card conservation, and a valid finish order.
    #[test]
    fn random_rounds_terminate_and_conserve_cards(
        n in 3usize..=10,
        seed in any::<u64>(),
        double_deck in any::<bool>(),
        first_card_wins in any::<bool>(),
        draw_rule_for_all in any::<bool>(),
    ) {
        let settings = Settings {
            double_deck,
            first_card_wins,
            draw_rule_for_all,
            ..Settings::default()
        };
        let mut game = Game::new(n, &settings, seed).unwrap();
        let deck_size = if n >= 7 || double_deck { 104 } else { 52 };
        let mut chooser = StdRng::seed_from_u64(seed ^ 0x5EED_CAFE);

        let mut plays = 0usize;
        while let Some(seat) = game.current_turn() {
            plays += 1;
            prop_assert!(plays <= MAX_PLAYS, "round did not terminate");

            let legal = game.legal_cards(seat);
            prop_assert!(!legal.is_empty(), "turn seat must have a legal card");
            let card = legal[chooser.gen_range(0..legal.len())];
            let outcome = game.play(seat, card).unwrap();

            let in_hands: usize = (0..n).map(|s| game.hand_len(s)).sum();
            let total = in_hands + game.current_trick().len() + game.waste_len();
            prop_assert_eq!(total, deck_size, "card count conserved");

            if outcome.round_over {
                prop_assert!(game.is_round_over());
                break;
            }
        }

        prop_assert!(game.is_round_over());
        let total: usize = (0..n).map(|s| game.hand_len(s)).sum::<usize>()
            + game.current_trick().len()
            + game.waste_len();
        prop_assert_eq!(total, deck_size);

        // Finish order is a permutation of all seats, Bhabhi last and unique.
        let mut sorted = game.finish_order().to_vec();
        sorted.sort_unstable();
        prop_assert_eq!(sorted, (0..n).collect::<Vec<_>>());
        let bhabhi = game.bhabhi().expect("round over implies a Bhabhi");
        prop_assert_eq!(*game.finish_order().last().unwrap(), bhabhi);
        prop_assert_eq!(game.finish_order().iter().filter(|&&s| s == bhabhi).count(), 1);

        // Exactly one seat takes the Bhabhi penalty (3).
        let penalties = game.penalties();
        prop_assert_eq!(penalties.len(), n);
        prop_assert_eq!(penalties.iter().filter(|&&p| p == 3).count(), 1);
        prop_assert_eq!(penalties[bhabhi], 3);
        for s in 0..n {
            prop_assert!(game.is_out(s));
        }
    }
}
