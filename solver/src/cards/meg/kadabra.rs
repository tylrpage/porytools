// Kadabra (MEG-55), Ability Psychic Draw: "Once during your turn, when you play this Pokémon
// from your hand to evolve 1 of your Pokémon, you may use this Ability. Draw 2 cards."
// Its attack Super Psy Bolt {P}, 30 is vanilla (no text).
// Owner, 2026-12-04: it also fires when a card effect puts Kadabra from the hand onto a
// Pokémon (Rare Candy).

card! {
    name: "Kadabra",
    print: "MEG-55",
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

    const ABRA: &str = "MEG-54";
    const KADABRA: &str = "MEG-55";
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![(ABRA.into(), 4), (KADABRA.into(), 4), (PSYCHIC.into(), 52)]
    }

    /// Your turn 2 (going first) with Abra Active and Kadabra in hand.
    fn ready() -> (Session<'static>, Id, Id) {
        let hand = [ABRA, KADABRA, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
        let card = in_hand(&s, KADABRA)[0];
        (s, abra, card)
    }

    #[test]
    fn evolving_from_the_hand_offers_psychic_draw_and_it_draws_2() {
        let (mut s, abra, card) = ready();
        let hand = s.state().players[0].hand.len();
        s.submit(Command::Evolve { card, onto: abra }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::May,
                options: vec![Pick::Card(abra)],
                min: 0,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(abra)]).unwrap();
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
        assert_eq!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: abra
            }
        );
        assert_eq!(s.state().players[0].hand.len(), hand - 1 + 2);
        assert_checks(&s);
    }

    #[test]
    fn declined_it_draws_nothing() {
        let (mut s, abra, card) = ready();
        let hand = s.state().players[0].hand.len();
        s.submit(Command::Evolve { card, onto: abra }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }

    #[test]
    fn psychic_draw_is_not_a_command() {
        let (mut s, abra, card) = ready();
        s.submit(Command::Evolve { card, onto: abra }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: abra }),
            Err(Reason::TriggeredAbility)
        );
        assert_checks(&s);
    }
}
