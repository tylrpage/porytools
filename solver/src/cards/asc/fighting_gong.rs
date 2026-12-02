// Fighting Gong (ASC-187): "Search your deck for a Basic Fighting Energy card or a Basic
// Fighting Pokémon, reveal it, and put it into your hand. Then, shuffle your deck."

card! {
    name: "Fighting Gong",
    print: "ASC-187",
    review: Draft,
    item: search(
        Deck,
        basic_energy().of_type(Fighting).or(basic_pokemon().of_type(Fighting)),
        up_to(1),
        Hand,
    )
    .reveal()
    .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason};
    use crate::game::action::{ActionKind, ChangeKind, Loc, NewCard, Seen, Zone};
    use crate::game::record::Contents;

    const FIGHTING_GONG: &str = "MEG-116";
    const RIOLU: &str = "MEG-76";
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73";
    const DUNSPARCE: &str = "PRE-79";
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    const PRIZES: [&str; 6] = [PSYCHIC; 6];
    const HAND: [&str; 7] = [RIOLU, FIGHTING_GONG, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 2),
            (MAKUHITA.into(), 1),
            (HARIYAMA.into(), 2),
            (DUNSPARCE.into(), 2),
            (FIGHTING.into(), 3),
            (FIGHTING_GONG.into(), 1),
            (PSYCHIC.into(), 49),
        ]
    }

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    #[test]
    fn finds_a_basic_fighting_energy_or_a_basic_fighting_pokemon_only() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, PSYCHIC);
        let gong = in_hand(&s, FIGHTING_GONG)[0];
        s.submit(Command::PlayCard { card: gong }).unwrap();

        // Not Hariyama (a Stage 1), Dunsparce (Colorless) or Psychic Energy.
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 1));
        let mut found = search.options.clone();
        found.sort_by_key(|p| format!("{p:?}"));
        let expected = [FIGHTING, FIGHTING, FIGHTING, MAKUHITA, RIOLU].map(|p| Pick::Print(p.into()));
        assert_eq!(found, expected);
        for other in [HARIYAMA, DUNSPARCE, PSYCHIC] {
            assert_eq!(
                s.answer(&[Pick::Print(other.into())]),
                Err(Reason::NotAnOption),
                "{other}"
            );
        }
        s.answer(&[Pick::Print(FIGHTING.into())]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::PlayCard {
                player: 0,
                card: gong
            }
        );
        let energy = in_hand(&s, FIGHTING);
        assert_eq!(energy.len(), 1);
        let changes = last_changes(&s);
        assert_eq!(
            changes[0],
            ChangeKind::Move {
                cards: vec![gong],
                to: to(Zone::Pending)
            }
        );
        assert!(matches!(changes[1], ChangeKind::LookAtDeck { player: 0, .. }));
        assert_eq!(
            changes[2..],
            [
                ChangeKind::FromDeck {
                    player: 0,
                    cards: vec![NewCard {
                        id: energy[0],
                        card: Some(FIGHTING.into())
                    }],
                    to: to(Zone::Hand),
                    seen: Some(Seen::All),
                },
                ChangeKind::Shuffle { player: 0 },
                ChangeKind::Move {
                    cards: vec![gong],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_checks(&s);
    }

    #[test]
    fn finds_a_basic_fighting_pokemon() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, PSYCHIC);
        let gong = in_hand(&s, FIGHTING_GONG)[0];
        s.submit(Command::PlayCard { card: gong }).unwrap();
        s.answer(&[Pick::Print(MAKUHITA.into())]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, MAKUHITA).len(), 1);
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_played() {
        // 14 cards: 7 in hand, 6 prizes and the draw for turn.
        let deck: Contents = vec![(RIOLU.into(), 1), (FIGHTING_GONG.into(), 1), (PSYCHIC.into(), 12)];
        let s = your_turn_1(deck, &HAND, 0, &PRIZES, PSYCHIC);
        assert_eq!(s.state().players[0].deck.size(), 0);
        let gong = in_hand(&s, FIGHTING_GONG)[0];
        let command = Command::PlayCard { card: gong };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::WouldHaveNoEffect))));
        let mut s = s;
        assert_eq!(s.submit(command), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }
}
