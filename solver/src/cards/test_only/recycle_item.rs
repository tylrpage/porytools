// Recycle Item (TEST-14), test-only: "Shuffle up to 2 Pokémon from your discard pile into your
// deck." Sacred Ash's shape: a search of the discard pile into the deck, then a shuffle.

card! {
    name: "Recycle Item",
    print: "TEST-14",
    review: Draft,
    item: search(Discard, pokemon(), up_to(2), Deck).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (RECYCLE_ITEM.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    /// Your turn 1 with these cards of your hand in your discard pile.
    fn with_discarded(discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let hand = [MAKUHITA, RECYCLE_ITEM, MAKUHITA, RIOLU, RIOLU, FIGHTING, FIGHTING];
        let s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let mut cards: Vec<Id> = Vec::new();
        for print in discarded {
            let card = in_hand(&s, print)
                .into_iter()
                .find(|c| {
                    !cards.contains(c)
                        && Some(*c) != s.state().players[0].active.as_ref().map(|pk| pk.stack[0])
                })
                .unwrap();
            cards.push(card);
        }
        (with_in_discard(&s, &cards), cards)
    }

    #[test]
    fn shuffles_the_chosen_pokemon_from_the_discard_pile_into_the_deck() {
        let (mut s, discarded) = with_discarded(&[MAKUHITA, FIGHTING, RIOLU, RIOLU]);
        let [makuhita, energy, riolu, other] = discarded[..] else {
            unreachable!()
        };
        let deck = s.state().players[0].deck.size();
        let card = in_hand(&s, RECYCLE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();

        // The Pokémon, up to 2; not the Energy.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Card(makuhita), Pick::Card(riolu), Pick::Card(other)],
                min: 0,
                max: 2,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita), Pick::Card(riolu)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![card],
                    to: to(Zone::Pending)
                },
                ChangeKind::ToDeck {
                    cards: vec![makuhita, riolu],
                    pos: DeckPos::Pool
                },
                ChangeKind::Shuffle { player: 0 },
                ChangeKind::Move {
                    cards: vec![card],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_eq!(s.state().players[0].deck.size(), deck + 2);
        assert_eq!(s.state().players[0].discard, vec![energy, other, card]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_it_may_still_take_none() {
        let (mut s, discarded) = with_discarded(&[RIOLU, FIGHTING]);
        let card = in_hand(&s, RECYCLE_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Card(discarded[0])],
                min: 0,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1..],
            [
                ChangeKind::Shuffle { player: 0 },
                ChangeKind::Move {
                    cards: vec![card],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_pokemon_in_the_discard_pile_it_cannot_be_played() {
        let (mut s, _) = with_discarded(&[FIGHTING]);
        let card = in_hand(&s, RECYCLE_ITEM)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
