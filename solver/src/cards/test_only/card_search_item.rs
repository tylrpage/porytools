// Card Search Item (TEST-33), test-only: "Search your deck for a card and put it into your hand.
// Then, shuffle your deck." A search for "any card" must take one while the deck has cards
// (owner, 2026-12-07, `docs/rulings.md` "Playing a card"); no real card file has one yet. It
// lets the solver's tests check that such a search is never answered with nothing (ticket
// M6b 26).

card! {
    name: "Card Search Item",
    print: "TEST-33",
    review: Draft,
    item: search(Deck, any_card(), exactly(1), Hand).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn it_must_take_one_card_of_any_kind() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (CARD_SEARCH_ITEM.into(), 1),
            (FIGHTING.into(), 55),
        ];
        let hand = [
            RIOLU,
            CARD_SEARCH_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let before = in_hand(&s, RIOLU).len();
        let card = in_hand(&s, CARD_SEARCH_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((choice.kind, choice.min, choice.max), (ChoiceKind::Search, 1, 1));
        let prints: Vec<&str> = choice
            .options
            .iter()
            .filter_map(|o| match o {
                Pick::Print(p) => Some(p.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            prints.contains(&RIOLU) && prints.contains(&FIGHTING),
            "{prints:?}"
        );
        assert!(s.answer(&[]).is_err(), "taking nothing is refused");
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
        while !matches!(s.pause(), Pause::Commands(_)) {
            s.roll().unwrap();
        }
        assert_eq!(in_hand(&s, RIOLU).len(), before + 1);
    }
}
