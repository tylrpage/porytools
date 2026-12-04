// Energy Draw 2 Pokémon (TEST-10), test-only: a Basic Pokémon with the Ability "Once during
// your turn, you may discard a Basic Fighting Energy card from your hand in order to use this
// Ability. Draw 2 cards." Beside Lunar Cycle it competes for the same Energy, so the line
// rules' tests can show two drawing Abilities valued as options (ticket M6a 05).

card! {
    name: "Energy Draw 2 Pokémon",
    print: "TEST-10",
    review: Draft,
    ability: once_per_turn(only_if(discard(Hand, 1).of(basic_energy().of_type(Fighting))).then(draw(2))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause, Reason};
    use crate::game::record::Contents;

    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![
            (ENERGY_DRAW_2_POKEMON.into(), 4),
            (FIGHTING.into(), 4),
            (PSYCHIC.into(), 52),
        ]
    }

    #[test]
    fn it_discards_a_basic_fighting_energy_and_draws_2() {
        let hand = [
            ENERGY_DRAW_2_POKEMON,
            FIGHTING,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::UseAbility { pokemon }).unwrap();
        assert!(
            matches!(
                s.pause(),
                Pause::Chance(Chance {
                    kind: ChanceKind::Cards { player: 0, count: 2 },
                    ..
                })
            ),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert_eq!(s.state().players[0].discard, vec![energy]);
        assert_checks(&s);
    }

    #[test]
    fn without_a_basic_fighting_energy_in_hand_it_cannot_be_used() {
        let hand = [
            ENERGY_DRAW_2_POKEMON,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
        assert_eq!(
            s.submit(Command::UseAbility { pokemon }),
            Err(Reason::ConditionNotMet)
        );
        assert_checks(&s);
    }
}
