// Evolve Draw Stage 2 (TEST-13), test-only, Ability Evolve Draw 3: "Once during your turn,
// when you play this Pokémon from your hand to evolve 1 of your Pokémon, you may use this
// Ability. Draw 3 cards." Alakazam's Psychic Draw shape: Rare Candy plays it from the hand to
// evolve too (owner, 2026-12-04).

card! {
    name: "Evolve Draw Stage 2",
    print: "TEST-13",
    review: Draft,
    ability: once_per_turn(draw(3)).when_played_from_hand_to_evolve().may(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Choice, ChoiceKind, Command, Pause, Pick};
    use crate::game::action::ActionKind;
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const RARE_CANDY: &str = "MEG-125";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn put_on_by_rare_candy_it_offers_the_ability_and_draws_3() {
        let deck: Contents = vec![
            (MAKUHITA.into(), 4),
            (RARE_CANDY.into(), 4),
            (EVOLVE_DRAW_STAGE_2.into(), 4),
            (FIGHTING.into(), 48),
        ];
        let hand = [
            MAKUHITA,
            RARE_CANDY,
            EVOLVE_DRAW_STAGE_2,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        next_turn(&mut s, FIGHTING);
        let makuhita = s.state().players[0].active.as_ref().unwrap().stack[0];
        let candy = in_hand(&s, RARE_CANDY)[0];
        let hand = s.state().players[0].hand.len();
        s.submit(Command::PlayCard { card: candy }).unwrap();

        // After Rare Candy's action, whose card went from the hand onto Makuhita.
        assert!(matches!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::PlayCard { .. }
        ));
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::May,
                options: vec![Pick::Card(makuhita)],
                min: 0,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita)]).unwrap();
        assert!(
            matches!(
                s.pause(),
                Pause::Chance(Chance {
                    kind: ChanceKind::Cards { player: 0, count: 3 },
                    ..
                })
            ),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 2 + 3);
        assert_checks(&s);
    }
}
