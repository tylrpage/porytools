// Item Search Item (TEST-32), test-only: "Search your deck for an Item card, reveal it, and put
// it into your hand. Then, shuffle your deck." No real card file searches for an Item yet; this
// one lets the solver's tests find a Rare Candy with a search (ticket M6b 19).

card! {
    name: "Item Search Item",
    print: "TEST-32",
    review: Draft,
    item: search(Deck, item(), up_to(1), Hand)
        .reveal()
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";
    const RARE_CANDY: &str = "MEG-125";
    const SUPPORTER: &str = "MEG-119"; // Lillie's Determination

    #[test]
    fn it_finds_an_item_and_nothing_else() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (RARE_CANDY.into(), 1),
            (SUPPORTER.into(), 1),
            (ITEM_SEARCH_ITEM.into(), 2),
            (FIGHTING.into(), 52),
        ];
        let hand = [
            RIOLU,
            ITEM_SEARCH_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, ITEM_SEARCH_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::Search);
        assert_eq!(choice.max, 1);
        // Rare Candy and the other Item Search Item are Items; Riolu and the Supporter aren't.
        let prints: Vec<&str> = choice
            .options
            .iter()
            .filter_map(|o| match o {
                Pick::Print(p) => Some(p.as_str()),
                _ => None,
            })
            .collect();
        assert!(prints.contains(&RARE_CANDY), "{prints:?}");
        assert!(prints.contains(&ITEM_SEARCH_ITEM), "{prints:?}");
        assert!(
            !prints.contains(&RIOLU) && !prints.contains(&SUPPORTER),
            "{prints:?}"
        );
        s.answer(&[Pick::Print(RARE_CANDY.into())]).unwrap();
        while !matches!(s.pause(), Pause::Commands(_)) {
            s.roll().unwrap();
        }
        assert_eq!(in_hand(&s, RARE_CANDY).len(), 1);
    }
}
