// Search 2 Item (TEST-8), test-only: "Search your deck for up to 2 Pokémon, reveal them, and put
// them into your hand. Then, shuffle your deck." No real card file searches more than 1 card
// into the hand yet; this one lets the line rules' tests take two copies with one search.

card! {
    name: "Search 2 Item",
    print: "TEST-8",
    review: Draft,
    item: search(Deck, pokemon(), up_to(2), Hand)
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

    #[test]
    fn it_takes_up_to_two_pokemon_into_the_hand() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (FIGHTING.into(), 54),
            (SEARCH_2_ITEM.into(), 2),
        ];
        let hand = [
            RIOLU,
            SEARCH_2_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let card = in_hand(&s, SEARCH_2_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // Your first deck search: the prizes are known after it, all Energy.
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(choice.kind, ChoiceKind::Search);
        assert_eq!(choice.max, 2);
        let riolu = Pick::Print(RIOLU.into());
        s.answer(&[riolu.clone(), riolu]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, RIOLU).len(), 2);
    }
}
