// Draw 2 Pokémon (TEST-9), test-only: a Basic Pokémon with the Ability "Once during your
// turn, you may draw 2 cards." A plain drawing Ability that isn't Lunar Cycle, so the line
// rules' tests show rule 5 reads the effect, not a card's name (ticket M6a 05).

card! {
    name: "Draw 2 Pokémon",
    print: "TEST-9",
    review: Draft,
    ability: once_per_turn(draw(2)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause, Reason};
    use crate::game::record::Contents;

    const PSYCHIC: &str = "MEE-5";

    #[test]
    fn once_during_your_turn_it_draws_2() {
        let deck: Contents = vec![(DRAW_2_POKEMON.into(), 4), (PSYCHIC.into(), 56)];
        let hand = [
            DRAW_2_POKEMON,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let pokemon = s.state().players[0].active.as_ref().unwrap().stack[0];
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
        assert_eq!(s.state().players[0].hand.len(), 6 + 1 + 2);
        assert_eq!(
            s.submit(Command::UseAbility { pokemon }),
            Err(Reason::AbilityAlreadyUsed)
        );
        assert_checks(&s);
    }
}
