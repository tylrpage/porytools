// Zeraora (TEF-57), Shocking Knuckle {C}, 20: "Flip a coin. If heads, your opponent's Active
// Pokémon is now Paralyzed." Its other attack, Strong Volt, isn't supported yet.
// Kept as a test of the Paralyzed attack (owner, 2026-11-29): the card stays unsupported
// until Strong Volt can be built.

card! {
    name: "Zeraora",
    print: "TEF-57",
    review: Draft,
    attack "Shocking Knuckle": flip_a_coin().if_heads(opponents_active_is_now(Paralyzed)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
    use crate::game::action::{ActionKind, ChangeKind, Coin, ConditionKind};

    const ZERAORA: &str = "TEF-57";
    const LIGHTNING: &str = "MEE-4";

    /// Shocking Knuckle with the coin called `coin`: the attack's node.
    fn shocking_knuckle(coin: Coin) -> (Session<'static>, usize) {
        let mut s = attacker_ready(ZERAORA, LIGHTNING, 1);
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Chance(Chance {
                kind: ChanceKind::CoinFlip,
                pool: vec![],
                unknown: None,
            })
        );
        s.call(Outcome::Coin(coin)).unwrap();
        assert!(matches!(
            s.record().nodes[at].action.kind,
            ActionKind::Attack { .. }
        ));
        (s, at)
    }

    fn changes(s: &Session, at: usize) -> Vec<ChangeKind> {
        s.record().nodes[at]
            .action
            .changes
            .iter()
            .map(|c| c.kind.clone())
            .collect()
    }

    #[test]
    fn shocking_knuckle_on_a_called_heads_paralyzes_the_opponents_active() {
        let (s, at) = shocking_knuckle(Coin::Heads);
        let target = opponents_active(&s);
        assert_eq!(
            changes(&s, at),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 20
                },
                ChangeKind::CoinFlip { result: Coin::Heads },
                ChangeKind::Condition {
                    pokemon: target,
                    add: Some(ConditionKind::Paralyzed),
                    remove: None
                },
            ]
        );
        assert!(s.record().nodes[at].called);
        // After the attack (the passive opponent's turn has since passed, and its Checkup
        // ended the paralysis).
        let after = crate::game::fold(s.record(), Some(at)).unwrap();
        let theirs = after.players[1].active.as_ref().unwrap();
        assert_eq!(theirs.conditions.rotation, Some(ConditionKind::Paralyzed));
        assert_checks(&s);
    }

    #[test]
    fn shocking_knuckle_on_tails_only_does_its_damage() {
        let (s, at) = shocking_knuckle(Coin::Tails);
        let target = opponents_active(&s);
        assert_eq!(
            changes(&s, at),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 20
                },
                ChangeKind::CoinFlip { result: Coin::Tails },
            ]
        );
        assert_eq!(opponents_conditions(&s), Default::default());
        assert_checks(&s);
    }

    #[test]
    fn shocking_knuckle_rolled_writes_one_coin_flip() {
        let mut s = attacker_ready(ZERAORA, LIGHTNING, 1);
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        s.roll().unwrap();
        let flips = changes(&s, at)
            .into_iter()
            .filter(|c| matches!(c, ChangeKind::CoinFlip { .. }))
            .count();
        assert_eq!(flips, 1);
        assert!(!s.record().nodes[at].called);
    }
}
