// Buddy-Buddy Poffin (ASC-184): "Search your deck for up to 2 Basic Pokémon with 70 HP or less
// and put them onto your Bench. Then, shuffle your deck."

card! {
    name: "Buddy-Buddy Poffin",
    print: "ASC-184",
    review: Draft,
    item: search(Deck, basic_pokemon().hp_at_most(70), up_to(2), Bench).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason};
    use crate::game::action::{ChangeKind, Loc, NewCard, Zone};
    use crate::game::record::Contents;

    const POFFIN: &str = "TEF-144";
    const DREEPY: &str = "TWM-128"; // Basic, 70 HP
    const BUDEW: &str = "PRE-4"; // Basic, 30 HP
    const MAKUHITA: &str = "MEG-72"; // Basic, 80 HP
    const FLOETTE: &str = "TWM-87"; // Stage 1, 70 HP
    const FIGHTING: &str = "MEE-14";

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    fn deck() -> Contents {
        vec![
            (DREEPY.into(), 2),
            (BUDEW.into(), 1),
            (MAKUHITA.into(), 8),
            (FLOETTE.into(), 2),
            (FIGHTING.into(), 43),
            (POFFIN.into(), 4),
        ]
    }

    fn play(hand: &[&str], bench: usize) -> crate::engine::Session<'static> {
        let mut s = your_turn_1(deck(), hand, bench, &PRIZES, FIGHTING);
        let poffin = in_hand(&s, POFFIN)[0];
        s.submit(Command::PlayCard { card: poffin }).unwrap();
        s
    }

    #[test]
    fn puts_up_to_2_basic_pokemon_with_70_hp_or_less_onto_the_bench_then_shuffles() {
        let hand = [MAKUHITA, POFFIN, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = play(&hand, 0);
        let poffin = s.state().players[0].pending[0];

        // Dreepy (70 HP) and Budew (30 HP); not Makuhita (80 HP) nor Floette (a Stage 1).
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 2));
        let mut found = search.options.clone();
        found.sort_by_key(|p| format!("{p:?}"));
        let mut expected = vec![
            Pick::Print(BUDEW.into()),
            Pick::Print(DREEPY.into()),
            Pick::Print(DREEPY.into()),
        ];
        expected.sort_by_key(|p| format!("{p:?}"));
        assert_eq!(found, expected);
        for no in [MAKUHITA, FLOETTE] {
            assert_eq!(s.answer(&[Pick::Print(no.into())]), Err(Reason::NotAnOption));
        }
        s.answer(&[Pick::Print(DREEPY.into()), Pick::Print(BUDEW.into())])
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let bench: Vec<_> = s.state().players[0].bench.iter().map(|pk| pk.stack[0]).collect();
        assert_eq!(bench.len(), 2);
        assert_eq!(s.state().print_of(bench[0]), Some(DREEPY));
        assert_eq!(s.state().print_of(bench[1]), Some(BUDEW));
        let changes = last_changes(&s);
        assert!(matches!(changes[1], ChangeKind::LookAtDeck { player: 0, .. }));
        assert_eq!(
            changes[2..],
            [
                ChangeKind::FromDeck {
                    player: 0,
                    cards: vec![
                        NewCard {
                            id: bench[0],
                            card: Some(DREEPY.into())
                        },
                        NewCard {
                            id: bench[1],
                            card: Some(BUDEW.into())
                        },
                    ],
                    to: to(Zone::Bench),
                    seen: None,
                },
                ChangeKind::Shuffle { player: 0 },
                ChangeKind::Move {
                    cards: vec![poffin],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_checks(&s);
    }

    #[test]
    fn choosing_none_benches_nothing_and_still_shuffles() {
        let hand = [MAKUHITA, POFFIN, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = play(&hand, 0);
        s.answer(&[]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].bench.is_empty());
        let changes = last_changes(&s);
        assert_eq!(changes.len(), 4, "{changes:?}");
        assert_eq!(changes[2], ChangeKind::Shuffle { player: 0 });
        assert_checks(&s);
    }

    #[test]
    fn with_4_benched_pokemon_it_offers_at_most_1() {
        let hand = [MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, POFFIN, FIGHTING];
        let mut s = play(&hand, 4);
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 1));
        assert_eq!(
            s.answer(&[Pick::Print(DREEPY.into()), Pick::Print(BUDEW.into())]),
            Err(Reason::TooMany)
        );
        s.answer(&[Pick::Print(BUDEW.into())]).unwrap();
        assert_eq!(s.state().players[0].bench.len(), 5);
        assert_checks(&s);
    }

    #[test]
    fn with_a_full_bench_it_cannot_be_played() {
        // Both players can see the Bench is full, so Poffin would do nothing.
        let hand = [MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, MAKUHITA, POFFIN];
        let mut s = your_turn_1(deck(), &hand, 5, &PRIZES, FIGHTING);
        let poffin = in_hand(&s, POFFIN)[0];
        let command = Command::PlayCard { card: poffin };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::WouldHaveNoEffect))));
        assert_eq!(s.submit(command), Err(Reason::WouldHaveNoEffect));
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_played() {
        // 14 cards: 7 in hand, 6 prizes and the draw for turn leave the deck empty, which
        // both players can see.
        let deck: Contents = vec![(MAKUHITA.into(), 1), (POFFIN.into(), 1), (FIGHTING.into(), 12)];
        let hand = [MAKUHITA, POFFIN, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck, &hand, 0, &PRIZES, FIGHTING);
        assert_eq!(s.state().players[0].deck.size(), 0);
        let poffin = in_hand(&s, POFFIN)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card: poffin }),
            Err(Reason::WouldHaveNoEffect)
        );
    }
}
