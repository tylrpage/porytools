// Abra (MEG-54), Teleportation Attack {P}, 10: "Switch this Pokémon with 1 of your Benched
// Pokémon."
// An attack is legal whatever its effect does: with an empty Bench it still does its damage,
// and the switch does nothing.

card! {
    name: "Abra",
    print: "MEG-54",
    review: Draft,
    attack "Teleportation Attack": switch_active(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::Session;
    use crate::engine::{ChoiceKind, Pause, Pick};
    use crate::game::action::ChangeKind;
    use crate::game::record::Contents;
    use crate::game::{Id, Player};

    const ABRA: &str = "MEG-54";
    const MAKUHITA: &str = "MEG-72";
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![(ABRA.into(), 4), (MAKUHITA.into(), 4), (PSYCHIC.into(), 52)]
    }

    /// Abra Active with a Psychic Energy, going second, with `bench` Makuhita on the Bench.
    fn abra_ready(bench: usize) -> Session<'static> {
        let mut hand = vec![ABRA];
        hand.extend(std::iter::repeat_n(MAKUHITA, bench));
        hand.resize(7, PSYCHIC);
        let mut s = your_turn_1_going_second(deck(), &hand, bench, &[PSYCHIC; 6], PSYCHIC);
        let card = in_hand(&s, PSYCHIC)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(crate::engine::Command::AttachEnergy { card, onto })
            .unwrap();
        s
    }

    fn benched(s: &Session, player: Player) -> Vec<Id> {
        s.state().players[player as usize]
            .bench
            .iter()
            .map(|pk| pk.stack[0])
            .collect()
    }

    #[test]
    fn teleportation_attack_does_10_then_switches_abra_with_your_benched_pokemon() {
        let mut s = abra_ready(1);
        let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
        let makuhita = benched(&s, 0)[0];
        let target = opponents_active(&s);

        assert_eq!(
            attack(&mut s, 0),
            [
                ChangeKind::Damage {
                    pokemon: target,
                    amount: 10
                },
                ChangeKind::Switch {
                    player: 0,
                    bench: makuhita
                },
            ]
        );
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack[0], makuhita);
        assert_eq!(benched(&s, 0), [abra]);
        assert_checks(&s);
    }

    #[test]
    fn with_two_benched_pokemon_you_choose_which_one_comes_in() {
        let mut s = abra_ready(2);
        let bench = benched(&s, 0);
        s.submit(crate::engine::Command::Attack { attack: 0 }).unwrap();

        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::Benched);
        assert_eq!(
            choice.options,
            bench.iter().map(|&id| Pick::Card(id)).collect::<Vec<_>>()
        );
        assert_eq!((choice.min, choice.max), (1, 1));
        s.answer(&[Pick::Card(bench[1])]).unwrap();
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack[0], bench[1]);
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_bench_it_still_does_10_and_the_switch_does_nothing() {
        let mut s = abra_ready(0);
        let target = opponents_active(&s);

        assert_eq!(
            attack(&mut s, 0),
            [ChangeKind::Damage {
                pokemon: target,
                amount: 10
            }]
        );
        // The attack ended the turn: the passive opponent has had theirs.
        assert!(
            !matches!(s.pause(), Pause::Choice(_) | Pause::Stopped(_)),
            "{:?}",
            s.pause()
        );
        assert_checks(&s);
    }
}
