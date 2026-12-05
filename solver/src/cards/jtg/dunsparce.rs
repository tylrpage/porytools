// Dunsparce (JTG-120), Trading Places {C}: "Switch this Pokémon with 1 of your Benched
// Pokémon."
// An attack is legal whatever its effect does: with an empty Bench the switch does nothing.
// Ram {C}{C}, 20, has no text, so it needs no script.

card! {
    name: "Dunsparce",
    print: "JTG-120",
    review: Draft,
    attack "Trading Places": switch_active(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::Session;
    use crate::engine::{ChoiceKind, Pause, Pick};
    use crate::game::action::ChangeKind;
    use crate::game::record::Contents;
    use crate::game::{Id, Player};

    const DUNSPARCE: &str = "JTG-120";
    const MAKUHITA: &str = "MEG-72";
    const ENERGY: &str = "MEE-5";

    fn deck() -> Contents {
        vec![(DUNSPARCE.into(), 4), (MAKUHITA.into(), 4), (ENERGY.into(), 52)]
    }

    /// Dunsparce Active with an Energy, going second, with `bench` Makuhita on the Bench.
    fn dunsparce_ready(bench: usize) -> Session<'static> {
        let mut hand = vec![DUNSPARCE];
        hand.extend(std::iter::repeat_n(MAKUHITA, bench));
        hand.resize(7, ENERGY);
        let mut s = your_turn_1_going_second(deck(), &hand, bench, &[ENERGY; 6], ENERGY);
        let card = in_hand(&s, ENERGY)[0];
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
    fn trading_places_switches_dunsparce_with_your_benched_pokemon() {
        let mut s = dunsparce_ready(1);
        let dunsparce = s.state().players[0].active.as_ref().unwrap().stack[0];
        let makuhita = benched(&s, 0)[0];

        assert_eq!(
            attack(&mut s, 0),
            [ChangeKind::Switch {
                player: 0,
                bench: makuhita
            }]
        );
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack[0], makuhita);
        assert_eq!(benched(&s, 0), [dunsparce]);
        assert_checks(&s);
    }

    #[test]
    fn with_two_benched_pokemon_you_choose_which_one_comes_in() {
        let mut s = dunsparce_ready(2);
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
    fn with_an_empty_bench_the_attack_is_still_used_and_does_nothing() {
        let mut s = dunsparce_ready(0);

        assert_eq!(attack(&mut s, 0), []);
        assert!(
            !matches!(s.pause(), Pause::Choice(_) | Pause::Stopped(_)),
            "{:?}",
            s.pause()
        );
        assert_checks(&s);
    }
}
