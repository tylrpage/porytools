// Sacred Ash (DRI-168): "Shuffle up to 5 Pokémon from your discard pile into your deck."
// "Up to" over the discard pile in a Trainer takes at least 1 when there is one (owner
// 2026-12-07; TPCi Rules Team 2026-02-19, https://compendium.pokegym.net/ruling/2301/).

card! {
    name: "Sacred Ash",
    print: "DRI-168",
    review: Draft,
    item: search(Discard, pokemon(), up_to(5), Deck).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};
    use crate::game::record::Contents;

    const ASH: &str = "DRI-168";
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
            (ASH.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    /// Your turn 1 with `hand` (its first card Active) and these cards of your hand in your
    /// discard pile.
    fn with_discarded(hand: &[&str], discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let s = your_turn_1(deck(), hand, 0, &[FIGHTING; 6], FIGHTING);
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        let mut cards: Vec<Id> = Vec::new();
        for print in discarded {
            let card = in_hand(&s, print)
                .into_iter()
                .find(|c| !cards.contains(c) && *c != active)
                .unwrap();
            cards.push(card);
        }
        (with_in_discard(&s, &cards), cards)
    }

    const HAND: [&str; 7] = [MAKUHITA, ASH, MAKUHITA, RIOLU, RIOLU, FIGHTING, FIGHTING];

    #[test]
    fn shuffles_the_chosen_pokemon_from_the_discard_pile_into_the_deck() {
        let (mut s, discarded) = with_discarded(&HAND, &[MAKUHITA, FIGHTING, RIOLU, RIOLU]);
        let [makuhita, energy, riolu, other] = discarded[..] else {
            unreachable!()
        };
        let deck = s.state().players[0].deck.size();
        let card = in_hand(&s, ASH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // The 3 Pokémon, not the Energy.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Card(makuhita), Pick::Card(riolu), Pick::Card(other)],
                min: 1,
                max: 3,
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
    fn it_takes_up_to_5_pokemon() {
        let hand = [MAKUHITA, ASH, MAKUHITA, MAKUHITA, RIOLU, RIOLU, RIOLU];
        let (mut s, discarded) = with_discarded(&hand, &[MAKUHITA, MAKUHITA, RIOLU, RIOLU, RIOLU]);
        let card = in_hand(&s, ASH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: discarded.iter().map(|c| Pick::Card(*c)).collect(),
                min: 1,
                max: 5,
                only: Vec::new(),
            })
        );
        let all: Vec<Pick> = discarded.iter().map(|c| Pick::Card(*c)).collect();
        s.answer(&all).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].discard, vec![card]);
        assert_checks(&s);
    }

    #[test]
    fn it_must_take_at_least_one() {
        let (mut s, discarded) = with_discarded(&HAND, &[RIOLU, RIOLU, FIGHTING]);
        let card = in_hand(&s, ASH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.answer(&[]), Err(Reason::TooFew));
        s.answer(&[Pick::Card(discarded[0])]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            s.state().players[0].discard,
            vec![discarded[1], discarded[2], card]
        );
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_in_the_discard_pile_it_takes_it() {
        let (mut s, discarded) = with_discarded(&HAND, &[RIOLU, FIGHTING]);
        let card = in_hand(&s, ASH)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1..],
            [
                ChangeKind::ToDeck {
                    cards: vec![discarded[0]],
                    pos: DeckPos::Pool
                },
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
        let (mut s, _) = with_discarded(&HAND, &[FIGHTING]);
        let card = in_hand(&s, ASH)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
