// Mega Kangaskhan ex (MEG-104), Ability Run Errand: "Once during your turn, if this Pokémon is
// in the Active Spot, you may use this Ability. Draw 2 cards. You can't use more than 1 Run
// Errand Ability each turn."
// Rapid-Fire Combo {C}{C}{C}, damage "200+": "Flip a coin until you get tails. This attack
// does 50 more damage for each heads."
// The flips change the damage, so they come before it (owner, 2026-11-29).

card! {
    name: "Mega Kangaskhan ex",
    print: "MEG-104",
    review: Draft,
    ability: once_per_turn(provided(this_pokemon_is_active()).then(draw(2)))
        .only_one_per_turn_named("Run Errand"),
    attack "Rapid-Fire Combo": damage_for_each(50, heads_until_tails()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Coin};

    const KANGASKHAN: &str = "MEG-104";
    const MAKUHITA: &str = "MEG-72"; // 80 HP, Weakness Psychic
    const COLORLESS_USER: &str = "MEE-1";

    fn verdict(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, verdict)| verdict)
    }

    /// Going first, Mega Kangaskhan ex Active and another on the Bench.
    fn two_kangaskhan() -> Session<'static> {
        facing(&[KANGASKHAN, KANGASKHAN], 1, &[MAKUHITA], 0)
    }

    #[test]
    fn in_the_active_spot_run_errand_draws_2() {
        let mut s = two_kangaskhan();
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        assert_eq!(verdict(&s, active), Some(Ok(())));
        s.submit(Command::UseAbility { pokemon: active }).unwrap();
        assert!(matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: 2 },
                ..
            })
        ));
        s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn on_the_bench_run_errand_cannot_be_used() {
        let s = two_kangaskhan();
        let benched = s.state().players[0].bench[0].stack[0];
        assert_eq!(verdict(&s, benched), Some(Err(Reason::ConditionNotMet)));
        let mut s = s;
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: benched }),
            Err(Reason::ConditionNotMet)
        );
    }

    #[test]
    fn run_errand_is_once_a_turn() {
        let mut s = two_kangaskhan();
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::UseAbility { pokemon: active }).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
        assert_eq!(verdict(&s, active), Some(Err(Reason::AbilityAlreadyUsed)));
    }

    /// Rapid-Fire Combo against Makuhita, the coins called `coins` (tails last): the attack's
    /// changes.
    fn rapid_fire_combo(coins: &[Coin]) -> (Session<'static>, Id, Vec<ChangeKind>) {
        let s = facing_going_second(
            &[KANGASKHAN, COLORLESS_USER, COLORLESS_USER, COLORLESS_USER],
            0,
            &[MAKUHITA],
            0,
        );
        let mut s = with_on_active(&s, 0, &[COLORLESS_USER; 3]);
        let at = s.record().nodes.len();
        let target = opponents_active(&s);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        for &coin in coins {
            assert!(matches!(s.pause(), Pause::Chance(_)), "a flip until tails");
            s.call(Outcome::Coin(coin)).unwrap();
        }
        assert!(!matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::CoinFlip,
                ..
            })
        ));
        let changes = s.record().nodes[at]
            .action
            .changes
            .iter()
            .map(|c| c.kind.clone())
            .collect();
        (s, target, changes)
    }

    fn flips_then_damage(target: Id, coins: &[Coin], amount: u32) -> Vec<ChangeKind> {
        let mut changes: Vec<ChangeKind> = coins
            .iter()
            .map(|&result| ChangeKind::CoinFlip { result })
            .collect();
        changes.push(ChangeKind::Damage {
            pokemon: target,
            amount,
        });
        changes
    }

    #[test]
    fn two_heads_then_tails_do_200_and_50_for_each_heads() {
        let coins = [Coin::Heads, Coin::Heads, Coin::Tails];
        let (s, target, changes) = rapid_fire_combo(&coins);
        assert_eq!(changes, flips_then_damage(target, &coins, 300));
        assert_checks(&s);
    }

    #[test]
    fn tails_first_does_the_printed_200() {
        let coins = [Coin::Tails];
        let (s, target, changes) = rapid_fire_combo(&coins);
        assert_eq!(changes, flips_then_damage(target, &coins, 200));
        assert_checks(&s);
    }

    #[test]
    fn rolled_it_flips_until_tails() {
        let s = facing_going_second(
            &[KANGASKHAN, COLORLESS_USER, COLORLESS_USER, COLORLESS_USER],
            0,
            &[MAKUHITA],
            0,
        );
        let mut s = with_on_active(&s, 0, &[COLORLESS_USER; 3]);
        let at = s.record().nodes.len();
        let target = opponents_active(&s);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        while matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::CoinFlip,
                ..
            })
        ) {
            s.roll().unwrap();
        }
        let changes: Vec<ChangeKind> = s.record().nodes[at]
            .action
            .changes
            .iter()
            .map(|c| c.kind.clone())
            .collect();
        let heads = changes
            .iter()
            .filter(|c| **c == ChangeKind::CoinFlip { result: Coin::Heads })
            .count() as u32;
        let flips = changes
            .iter()
            .filter(|c| matches!(c, ChangeKind::CoinFlip { .. }))
            .count() as u32;
        assert_eq!(flips, heads + 1, "one tails, last");
        assert_eq!(
            changes.last(),
            Some(&ChangeKind::Damage {
                pokemon: target,
                amount: 200 + 50 * heads,
            })
        );
    }
}
