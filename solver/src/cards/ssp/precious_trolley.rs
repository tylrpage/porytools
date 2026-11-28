// Precious Trolley (SSP-185), ACE SPEC: "Search your deck for any number of Basic Pokémon and
// put them onto your Bench. Then, shuffle your deck."

card! {
    name: "Precious Trolley",
    print: "SSP-185",
    review: Draft,
    item: search(Deck, basic_pokemon(), any_number(), Bench).then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause};
    use crate::game::record::Contents;

    const TROLLEY: &str = "SSP-185";
    const MAKUHITA: &str = "MEG-72"; // Basic
    const HARIYAMA: &str = "MEG-73"; // Stage 1
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn offers_any_number_of_basic_pokemon_up_to_the_free_bench_spaces() {
        let deck: Contents = vec![
            (TROLLEY.into(), 1),
            (MAKUHITA.into(), 8),
            (HARIYAMA.into(), 4),
            (FIGHTING.into(), 47),
        ];
        let hand = [
            MAKUHITA, MAKUHITA, TROLLEY, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = your_turn_1(deck, &hand, 1, &[FIGHTING; 6], FIGHTING);
        let trolley = in_hand(&s, TROLLEY)[0];
        s.submit(Command::PlayCard { card: trolley }).unwrap();

        // 6 Makuhita left in the deck, no Hariyama; 4 free Bench spaces.
        let Pause::Choice(search) = s.pause().clone() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((search.kind, search.min, search.max), (ChoiceKind::Search, 0, 4));
        assert_eq!(search.options.len(), 6);
        s.answer(&search.options[..4]).unwrap();
        assert_eq!(s.state().players[0].bench.len(), 5);
        assert_checks(&s);
    }
}
