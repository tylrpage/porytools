// Riolu (PRE-50), Quick Attack {F}, damage "10+": "Flip a coin. If heads, this attack does 20
// more damage."
// The flip changes the damage, so it comes before it (owner, 2026-11-29).

card! {
    name: "Riolu",
    print: "PRE-50",
    review: Draft,
    attack "Quick Attack": damage_for_each(20, coin_heads(1)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
    use crate::game::action::{ChangeKind, Coin};

    const RIOLU: &str = "PRE-50";
    const FIGHTING: &str = "MEE-14";
    const MAKUHITA: &str = "MEG-72"; // Fighting, Weakness Psychic
    const KANGASKHAN: &str = "MEG-104"; // Mega Kangaskhan ex, Weakness Fighting

    /// Quick Attack against `defender`, the coin called `coin`: the attack's changes.
    fn quick_attack(defender: &str, coin: Coin) -> (Session<'static>, Vec<ChangeKind>) {
        let s = facing_going_second(&[RIOLU, FIGHTING], 0, &[defender], 0);
        let mut s = with_on_active(&s, 0, &[FIGHTING]);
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
        let changes = s.record().nodes[at]
            .action
            .changes
            .iter()
            .map(|c| c.kind.clone())
            .collect();
        (s, changes)
    }

    fn flip_then_damage(s: &Session, coin: Coin, amount: u32) -> Vec<ChangeKind> {
        vec![
            ChangeKind::CoinFlip { result: coin },
            ChangeKind::Damage {
                pokemon: opponents_active(s),
                amount,
            },
        ]
    }

    #[test]
    fn quick_attack_is_offered_now_its_damage_is_worked_out() {
        let s = facing_going_second(&[RIOLU, FIGHTING], 0, &[MAKUHITA], 0);
        let s = with_on_active(&s, 0, &[FIGHTING]);
        let verdict = s
            .legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack: 0 })
            .map(|(_, v)| v);
        assert_eq!(verdict, Some(Ok(())));
    }

    #[test]
    fn heads_flipped_before_the_damage_does_10_and_20_more() {
        let (s, changes) = quick_attack(MAKUHITA, Coin::Heads);
        assert_eq!(changes, flip_then_damage(&s, Coin::Heads, 30));
        assert!(s.record().nodes.iter().any(|n| n.called));
        assert_checks(&s);
    }

    #[test]
    fn tails_does_the_printed_10() {
        let (s, changes) = quick_attack(MAKUHITA, Coin::Tails);
        assert_eq!(changes, flip_then_damage(&s, Coin::Tails, 10));
        assert_checks(&s);
    }

    #[test]
    fn weakness_doubles_the_worked_out_damage() {
        // Heads: 30, ×2 for Mega Kangaskhan ex's Fighting Weakness.
        let (s, changes) = quick_attack(KANGASKHAN, Coin::Heads);
        assert_eq!(changes, flip_then_damage(&s, Coin::Heads, 60));
        let (s, changes) = quick_attack(KANGASKHAN, Coin::Tails);
        assert_eq!(changes, flip_then_damage(&s, Coin::Tails, 20));
        assert_checks(&s);
    }
}
