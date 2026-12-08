// Evolve Draw Pokémon (TEST-12), test-only, Ability Evolve Draw: "Once during your turn, when
// you play this Pokémon from your hand to evolve 1 of your Pokémon, you may use this Ability.
// Draw 2 cards." Kadabra's Psychic Draw shape, for `when_played_from_hand_to_evolve`.

card! {
    name: "Evolve Draw Pokémon",
    print: "TEST-12",
    review: Draft,
    ability: once_per_turn(draw(2)).when_played_from_hand_to_evolve().may(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::ActionKind;
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (EVOLVE_DRAW_POKEMON.into(), 4),
            (FIGHTING.into(), 52),
        ]
    }

    /// Your turn 2 (going first) with Makuhita Active and Evolve Draw Pokémon in hand.
    fn ready() -> (Session<'static>, Id, Id) {
        let hand = [
            MAKUHITA,
            EVOLVE_DRAW_POKEMON,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        next_turn(&mut s, FIGHTING);
        let makuhita = s.state().players[0].active.as_ref().unwrap().stack[0];
        let card = in_hand(&s, EVOLVE_DRAW_POKEMON)[0];
        (s, makuhita, card)
    }

    fn may(pokemon: Id) -> Pause {
        Pause::Choice(Choice {
            player: 0,
            kind: ChoiceKind::May,
            options: vec![Pick::Card(pokemon)],
            min: 0,
            max: 1,
            only: Vec::new(),
        })
    }

    #[test]
    fn evolving_from_the_hand_offers_the_ability_and_it_draws_2() {
        let (mut s, makuhita, card) = ready();
        let hand = s.state().players[0].hand.len();
        s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
        assert_eq!(s.pause(), &may(makuhita));
        s.answer(&[Pick::Card(makuhita)]).unwrap();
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
        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: makuhita
            }
        );
        assert_eq!(s.state().players[0].hand.len(), hand - 1 + 2);
        assert_checks(&s);
    }

    #[test]
    fn declined_it_draws_nothing() {
        let (mut s, makuhita, card) = ready();
        let hand = s.state().players[0].hand.len();
        s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }

    #[test]
    fn it_is_not_a_command() {
        let (mut s, makuhita, card) = ready();
        s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: makuhita }),
            Err(Reason::TriggeredAbility)
        );
        assert_checks(&s);
    }
}
