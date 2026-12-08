// Telepathic Psychic Energy (POR-88): "As long as this card is attached to a Pokémon, it
// provides Psychic Energy. When you attach this card from your hand to a Psychic Pokémon,
// search your deck for up to 2 Basic Psychic Pokémon and put them onto your Bench. Then,
// shuffle your deck."
// The search is an attach trigger (`docs/engine.md`, "Attach trigger"): only the turn's
// attachment from the hand fires it, its choice pauses inside that `attachEnergy`. When
// what both players can see shows it would do nothing (a full Bench, an empty deck), it
// doesn't run: no search, no shuffle (owner ruling, `docs/rulings.md`, "Playing a card").

card! {
    name: "Telepathic Psychic Energy",
    print: "POR-88",
    review: Draft,
    energy: provides(Psychic),
    when_attached_from_hand: onto(
        pokemon().of_type(Psychic),
        search(Deck, basic_pokemon().of_type(Psychic), up_to(2), Bench).then(shuffle_deck()),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::action::{ActionKind, ChangeKind, DeckPos};
    use crate::game::record::Contents;

    const TELEPATHIC: &str = "POR-88";
    const ABRA: &str = "MEG-54"; // Basic Psychic
    const KADABRA: &str = "MEG-55"; // Stage 1 Psychic
    const MAKUHITA: &str = "MEG-72"; // Basic Fighting
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (ABRA.into(), 8),
            (KADABRA.into(), 4),
            (MAKUHITA.into(), 8),
            (TELEPATHIC.into(), 4),
            (FIGHTING.into(), 36),
        ]
    }

    fn board(hand: &[&str], bench: usize) -> Session<'static> {
        your_turn_1(deck(), hand, bench, &[FIGHTING; 6], FIGHTING)
    }

    fn active(s: &Session) -> crate::game::Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    #[test]
    fn onto_a_non_psychic_pokemon_it_searches_nothing() {
        let hand = [
            MAKUHITA, TELEPATHIC, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = board(&hand, 0);
        let card = in_hand(&s, TELEPATHIC)[0];
        let onto = active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(last_changes(&s).len(), 1);
        assert!(s.state().players[0].bench.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn onto_a_psychic_pokemon_it_offers_up_to_2_basic_psychic_pokemon_inside_the_action() {
        let hand = [ABRA, TELEPATHIC, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = board(&hand, 0);
        let card = in_hand(&s, TELEPATHIC)[0];
        let onto = active(&s);
        let nodes = s.record().nodes.len();
        s.submit(Command::AttachEnergy { card, onto }).unwrap();

        // Abra only, one option per copy in the deck (8 less the Active): Kadabra isn't Basic,
        // Makuhita isn't Psychic.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Print(ABRA.into()); 7],
                min: 0,
                max: 2,
                only: Vec::new(),
            })
        );
        assert_eq!(s.record().nodes.len(), nodes);
        s.answer(&[Pick::Print(ABRA.into()), Pick::Print(ABRA.into())])
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.record().nodes.len(), nodes + 1);
        let action = &s.record().nodes.last().unwrap().action;
        assert_eq!(
            action.kind,
            ActionKind::AttachEnergy {
                player: 0,
                card,
                onto
            }
        );
        assert_eq!(s.state().players[0].bench.len(), 2);
        assert!(matches!(
            last_changes(&s).last(),
            Some(ChangeKind::Shuffle { player: 0 })
        ));
        assert_checks(&s);
    }

    #[test]
    fn it_takes_no_more_than_the_bench_has_room_for() {
        // Abra Active, 4 Benched: room for 1.
        let hand = [ABRA, ABRA, ABRA, ABRA, ABRA, TELEPATHIC, FIGHTING];
        let mut s = board(&hand, 4);
        let card = in_hand(&s, TELEPATHIC)[0];
        let onto = active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((choice.kind, choice.min, choice.max), (ChoiceKind::Search, 0, 1));
        s.answer(&[Pick::Print(ABRA.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench.len(), 5);
        assert_checks(&s);
    }

    /// Attaches the hand's Telepathic to the Active and asserts the trigger didn't run: the
    /// attachment alone, no choice, no shuffle.
    fn attaches_without_the_trigger(s: &mut Session) {
        let card = in_hand(s, TELEPATHIC)[0];
        let onto = active(s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(s),
            vec![ChangeKind::Move {
                cards: vec![card],
                to: crate::game::action::Loc {
                    zone: crate::game::action::Zone::Attached { on: onto },
                    player: None,
                },
            }]
        );
        assert_checks(s);
    }

    #[test]
    fn with_a_full_bench_it_neither_searches_nor_shuffles_and_the_known_top_stays() {
        // Abra Active, 5 Benched; a Fighting Energy from the hand put on top of the deck.
        let hand = [ABRA, ABRA, ABRA, ABRA, ABRA, ABRA, TELEPATHIC];
        let s = board(&hand, 5);
        let on_top = in_hand(&s, FIGHTING)[0];
        let mut s = with_changes(
            &s,
            vec![ChangeKind::ToDeck {
                cards: vec![on_top],
                pos: DeckPos::Top,
            }],
        );
        assert_eq!(s.state().players[0].deck.top, vec![on_top]);
        attaches_without_the_trigger(&mut s);
        assert_eq!(s.state().players[0].deck.top, vec![on_top]);
    }

    #[test]
    fn with_bench_room_and_an_empty_deck_it_neither_searches_nor_shuffles() {
        // 14 cards: the hand, the prizes and the draw leave the deck empty.
        let deck = vec![
            (ABRA.into(), 1),
            (TELEPATHIC.into(), 1),
            (FIGHTING.into(), 12),
        ];
        let hand = [ABRA, TELEPATHIC, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        assert_eq!(s.state().players[0].deck.size(), 0);
        attaches_without_the_trigger(&mut s);
    }

    #[test]
    fn with_bench_room_and_cards_in_the_deck_it_searches_even_with_no_basic_psychic_left() {
        // Your only Abra is the Active: the search finds nothing, but the deck is hidden, so
        // it still runs and shuffles.
        let deck = vec![
            (ABRA.into(), 1),
            (TELEPATHIC.into(), 1),
            (FIGHTING.into(), 58),
        ];
        let hand = [ABRA, TELEPATHIC, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, TELEPATHIC)[0];
        let onto = active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        if let Pause::Choice(choice) = s.pause().clone() {
            assert_eq!(choice.kind, ChoiceKind::Search);
            s.answer(&[]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(matches!(
            last_changes(&s).last(),
            Some(ChangeKind::Shuffle { player: 0 })
        ));
        assert_checks(&s);
    }
}
