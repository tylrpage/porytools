// Waning Test Pokémon (TEST-42), test-only. Wane {}, damage "100-": "Flip 3 coins. This attack
// does 50 less damage for each heads." Damage less for each of a count, not below 0
// (`docs/engine.md`, "Non-flat damage"): no real card file has a "-" attack yet.

card! {
    name: "Waning Test Pokémon",
    print: "TEST-42",
    review: Draft,
    attack "Wane": damage_for_each(50, coin_heads(3)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Coin};

    const MAKUHITA: &str = "MEG-72"; // 80 HP, no Weakness to Colorless

    /// Wane against Makuhita, the 3 coins called `coins`: the attack's changes.
    fn wane(coins: [Coin; 3]) -> (Session<'static>, Id, Vec<ChangeKind>) {
        let mut s = facing_going_second(&[WANING_POKEMON], 0, &[MAKUHITA], 0);
        let at = s.record().nodes.len();
        let target = opponents_active(&s);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        for coin in coins {
            assert!(matches!(s.pause(), Pause::Chance(_)));
            s.call(Outcome::Coin(coin)).unwrap();
        }
        let changes = s.record().nodes[at]
            .action
            .changes
            .iter()
            .map(|c| c.kind.clone())
            .collect();
        (s, target, changes)
    }

    fn flips(coins: [Coin; 3]) -> Vec<ChangeKind> {
        coins.map(|result| ChangeKind::CoinFlip { result }).to_vec()
    }

    #[test]
    fn each_heads_takes_50_off_the_printed_100_after_the_three_flips() {
        let coins = [Coin::Heads, Coin::Tails, Coin::Tails];
        let (s, target, changes) = wane(coins);
        let mut expected = flips(coins);
        expected.push(ChangeKind::Damage {
            pokemon: target,
            amount: 50,
        });
        assert_eq!(changes, expected);
        assert_checks(&s);
    }

    #[test]
    fn three_tails_do_the_printed_100() {
        let coins = [Coin::Tails; 3];
        let (_, target, changes) = wane(coins);
        let mut expected = flips(coins);
        expected.push(ChangeKind::Damage {
            pokemon: target,
            amount: 100,
        });
        assert_eq!(changes, expected);
    }

    #[test]
    fn three_heads_take_150_off_100_and_do_no_damage_not_less_than_0() {
        let coins = [Coin::Heads; 3];
        let (s, _, changes) = wane(coins);
        assert_eq!(changes, flips(coins));
        assert_checks(&s);
    }
}
