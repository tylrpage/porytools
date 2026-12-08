// Meowth ex (POR-62), Ability Last-Ditch Catch: "Once during your turn, when you play this
// Pokémon from your hand onto your Bench, you may use this Ability. Search your deck for a
// Supporter card, reveal it, and put it into your hand. Then, shuffle your deck. You can't use
// more than 1 Ability that has "Last-Ditch" in its name each turn." Its attack, Tuck Tail,
// isn't supported yet. Kept as a test of a triggered Ability (owner, 2026-11-29): the card
// stays unsupported until Tuck Tail can be built.
// It isn't offered with an empty deck (the search would do nothing), as for Dudunsparce.

card! {
    name: "Meowth ex",
    print: "POR-62",
    review: Draft,
    ability: once_per_turn(search(Deck, supporter(), up_to(1), Hand).reveal().then(shuffle_deck()))
        .when_played_from_hand_to_bench()
        .may()
        .only_one_per_turn_named("Last-Ditch"),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Loc, NewCard, Seen, Zone};
    use crate::game::record::Contents;

    const MEOWTH_EX: &str = "POR-62";
    const MAKUHITA: &str = "MEG-72";
    const LILLIE: &str = "ASC-192";
    const BOSS: &str = "ASC-183";
    const FIGHTING: &str = "MEE-14";
    const TROLLEY: &str = "SSP-185";

    const PRIZES: [&str; 6] = [FIGHTING; 6];
    const HAND: [&str; 7] = [
        MAKUHITA, MEOWTH_EX, MEOWTH_EX, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];

    fn deck() -> Contents {
        vec![
            (MEOWTH_EX.into(), 4),
            (MAKUHITA.into(), 4),
            (LILLIE.into(), 2),
            (BOSS.into(), 2),
            (TROLLEY.into(), 1),
            (FIGHTING.into(), 47),
        ]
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

    /// Plays the first Meowth ex in your hand onto your Bench.
    fn play_meowth(s: &mut Session) -> Id {
        let meowth = in_hand(s, MEOWTH_EX)[0];
        s.submit(Command::PlayBasic { card: meowth }).unwrap();
        meowth
    }

    #[test]
    fn played_from_your_hand_onto_your_bench_you_may_search_for_a_supporter_reveal_it_and_shuffle() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        let meowth = play_meowth(&mut s);
        assert_eq!(s.state().players[0].bench[0].stack, vec![meowth]);
        assert_eq!(s.pause(), &may(meowth));
        s.answer(&[Pick::Card(meowth)]).unwrap();

        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 1));
        let mut found = search.options.clone();
        found.sort_by_key(|p| format!("{p:?}"));
        let expected = [BOSS, BOSS, LILLIE, LILLIE].map(|p| Pick::Print(p.into()));
        assert_eq!(found, expected);
        s.answer(&[Pick::Print(LILLIE.into())]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: meowth
            }
        );
        let lillie = in_hand(&s, LILLIE)[0];
        let changes = last_changes(&s);
        assert!(matches!(changes[0], ChangeKind::LookAtDeck { player: 0, .. }));
        assert_eq!(
            changes[1..],
            [
                ChangeKind::FromDeck {
                    player: 0,
                    cards: vec![NewCard {
                        id: lillie,
                        card: Some(LILLIE.into())
                    }],
                    to: Loc {
                        zone: Zone::Hand,
                        player: None
                    },
                    seen: Some(Seen::All),
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert_checks(&s);
    }

    #[test]
    fn declining_writes_nothing_more_than_the_play() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        let meowth = play_meowth(&mut s);
        s.answer(&[]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::PlayBasic {
                player: 0,
                card: meowth
            }
        );
        assert_checks(&s);
    }

    #[test]
    fn after_a_yes_a_second_meowth_ex_played_that_turn_is_not_offered_it() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        let first = play_meowth(&mut s);
        s.answer(&[Pick::Card(first)]).unwrap();
        s.answer(&[Pick::Print(BOSS.into())]).unwrap();

        let second = play_meowth(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::PlayBasic {
                player: 0,
                card: second
            }
        );
        assert_checks(&s);
    }

    #[test]
    fn after_a_no_a_second_meowth_ex_played_that_turn_is_offered_it() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        play_meowth(&mut s);
        s.answer(&[]).unwrap();

        let second = play_meowth(&mut s);
        assert_eq!(s.pause(), &may(second));
    }

    #[test]
    fn the_limit_ends_with_the_turn() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        let first = play_meowth(&mut s);
        s.answer(&[Pick::Card(first)]).unwrap();
        s.answer(&[Pick::Print(BOSS.into())]).unwrap();
        next_turn(&mut s, FIGHTING);

        let second = play_meowth(&mut s);
        assert_eq!(s.pause(), &may(second));
    }

    #[test]
    fn it_is_not_a_command_while_on_the_bench() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, FIGHTING);
        let meowth = play_meowth(&mut s);
        s.answer(&[]).unwrap();

        let command = Command::UseAbility { pokemon: meowth };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::TriggeredAbility))));
        assert_eq!(s.submit(command), Err(Reason::TriggeredAbility));
    }

    #[test]
    fn placed_in_the_setup_as_the_active_or_on_the_bench_it_does_not_fire() {
        // `your_turn_1` fails unless your turn 1 goes straight to your commands.
        let hand = [
            MEOWTH_EX, MEOWTH_EX, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let s = your_turn_1(deck(), &hand, 1, &PRIZES, FIGHTING);
        assert_eq!(s.state().players[0].bench.len(), 1);
    }

    #[test]
    fn with_an_empty_deck_it_is_not_offered() {
        // 14 cards: 7 in hand, 6 prized and the draw for turn leave the deck empty, which
        // both players can see, so the search would do nothing.
        let deck: Contents = vec![(MEOWTH_EX.into(), 2), (MAKUHITA.into(), 1), (FIGHTING.into(), 11)];
        let mut s = your_turn_1(deck, &HAND, 0, &PRIZES, FIGHTING);
        assert_eq!(s.state().players[0].deck.size(), 0);
        play_meowth(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn put_onto_the_bench_by_precious_trolley_it_does_not_fire() {
        // Buddy-Buddy Poffin can't bench it (170 HP); Precious Trolley takes any Basic.
        let hand = [
            MAKUHITA, TROLLEY, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck(), &hand, 0, &PRIZES, FIGHTING);
        let trolley = in_hand(&s, TROLLEY)[0];
        s.submit(Command::PlayCard { card: trolley }).unwrap();
        s.answer(&[Pick::Print(MEOWTH_EX.into()), Pick::Print(MEOWTH_EX.into())])
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench.len(), 2);
        assert!(matches!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::PlayCard { .. }
        ));
        assert_checks(&s);
    }
}
