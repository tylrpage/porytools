// Poké Pad (30C-126): "Search your deck for a Pokémon that doesn't have a Rule Box, reveal
// it, and put it into your hand. Then, shuffle your deck. (Pokémon ex, Pokémon V, etc. have
// Rule Boxes.)"

card! {
    name: "Poké Pad",
    print: "30C-126",
    review: Draft,
    item: search(Deck, pokemon().without_rule_box(), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason};
    use crate::game::action::{ChangeKind, Loc, NewCard, Seen, Zone};
    use crate::game::record::Contents;

    const POKE_PAD: &str = "POR-81";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "MEG-77";
    const SPRIGATITO_EX: &str = "PR-SV-87";
    const FIGHTING: &str = "MEE-14";

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    #[test]
    fn finds_only_a_pokemon_without_a_rule_box() {
        let deck: Contents = vec![
            (MAKUHITA.into(), 1),
            (RIOLU.into(), 2),
            (MEGA_LUCARIO_EX.into(), 4),
            (SPRIGATITO_EX.into(), 2),
            (FIGHTING.into(), 47),
            (POKE_PAD.into(), 4),
        ];
        let hand = [
            MAKUHITA, POKE_PAD, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &PRIZES, FIGHTING);
        let pad = in_hand(&s, POKE_PAD)[0];
        s.submit(Command::PlayCard { card: pad }).unwrap();

        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 1));
        assert_eq!(search.options, vec![Pick::Print(RIOLU.into()); 2]);
        assert_eq!(
            s.answer(&[Pick::Print(MEGA_LUCARIO_EX.into())]),
            Err(Reason::NotAnOption)
        );
        assert_eq!(
            s.answer(&[Pick::Print(SPRIGATITO_EX.into())]),
            Err(Reason::NotAnOption)
        );
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();

        let riolu = in_hand(&s, RIOLU);
        assert_eq!(riolu.len(), 1);
        let changes = last_changes(&s);
        assert_eq!(
            changes[2],
            ChangeKind::FromDeck {
                player: 0,
                cards: vec![NewCard {
                    id: riolu[0],
                    card: Some(RIOLU.into())
                }],
                to: to(Zone::Hand),
                seen: Some(Seen::All),
            }
        );
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_played() {
        // Owner ruling (2026-11-28, provisional): unlike a deck with no Pokémon left, an empty
        // deck is public. 14 cards: 7 in hand, 6 prizes and the draw for turn.
        let deck: Contents = vec![(MAKUHITA.into(), 1), (POKE_PAD.into(), 1), (FIGHTING.into(), 12)];
        let hand = [
            MAKUHITA, POKE_PAD, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &PRIZES, FIGHTING);
        assert_eq!(s.state().players[0].deck.size(), 0);
        let pad = in_hand(&s, POKE_PAD)[0];
        let command = Command::PlayCard { card: pad };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::WouldHaveNoEffect))));
        assert_eq!(s.submit(command), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn with_no_pokemon_without_a_rule_box_left_in_the_deck_it_is_played_finds_nothing_and_shuffles() {
        // Your only Pokémon without a Rule Box is your Active; no player can see that the
        // deck has none, so Poké Pad can still be played.
        let deck: Contents = vec![
            (MAKUHITA.into(), 1),
            (MEGA_LUCARIO_EX.into(), 4),
            (FIGHTING.into(), 51),
            (POKE_PAD.into(), 4),
        ];
        let hand = [
            MAKUHITA, POKE_PAD, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &PRIZES, FIGHTING);
        let pad = in_hand(&s, POKE_PAD)[0];
        let command = Command::PlayCard { card: pad };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Ok(()))));
        s.submit(command).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let changes = last_changes(&s);
        assert_eq!(changes.len(), 4, "{changes:?}");
        assert_eq!(
            changes[0],
            ChangeKind::Move {
                cards: vec![pad],
                to: to(Zone::Pending)
            }
        );
        assert!(matches!(
            changes[1],
            ChangeKind::LookAtDeck {
                player: 0,
                contents: Some(_)
            }
        ));
        assert_eq!(changes[2], ChangeKind::Shuffle { player: 0 });
        assert_eq!(
            changes[3],
            ChangeKind::Move {
                cards: vec![pad],
                to: to(Zone::Discard)
            }
        );
        assert_eq!(s.state().players[0].discard, vec![pad]);
        assert_checks(&s);
    }
}
