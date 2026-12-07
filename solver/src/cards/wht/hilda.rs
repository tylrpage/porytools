// Hilda (WHT-84): "Search your deck for an Evolution Pokémon and an Energy card, reveal them,
// and put them into your hand. Then, shuffle your deck."

card! {
    name: "Hilda",
    print: "WHT-84",
    review: Draft,
    supporter: search(Deck, evolution_pokemon(), up_to(1), Hand)
        .reveal()
        .then(search(Deck, energy(), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::record::Contents;

    const HILDA: &str = "WHT-84";
    const MAKUHITA: &str = "MEG-72"; // Basic
    const HARIYAMA: &str = "MEG-73"; // Stage 1
    const ALAKAZAM: &str = "MEG-56"; // Stage 2
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (HARIYAMA.into(), 4),
            (ALAKAZAM.into(), 4),
            (HILDA.into(), 4),
            (FIGHTING.into(), 22),
            (PSYCHIC.into(), 22),
        ]
    }

    const HAND: [&str; 7] = [MAKUHITA, HILDA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];

    /// Your first deck search resolves the Prize cards (all Fighting Energy here) before it asks.
    fn roll_chances(s: &mut Session) {
        while let Pause::Chance(_) = s.pause() {
            s.roll().unwrap();
        }
    }

    fn search_options(s: &Session) -> Vec<Pick> {
        let Pause::Choice(choice) = s.pause() else {
            panic!("{:?}", s.pause());
        };
        assert_eq!((choice.kind, choice.min, choice.max), (ChoiceKind::Search, 0, 1));
        choice.options.clone()
    }

    #[test]
    fn searches_for_an_evolution_pokemon_then_an_energy_and_puts_them_in_the_hand() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, HILDA)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        roll_chances(&mut s);
        // Stage 1 or Stage 2, not the Basic.
        let evolutions = search_options(&s);
        assert!(evolutions.contains(&Pick::Print(HARIYAMA.into())));
        assert!(evolutions.contains(&Pick::Print(ALAKAZAM.into())));
        assert!(!evolutions.contains(&Pick::Print(MAKUHITA.into())));
        s.answer(&[Pick::Print(ALAKAZAM.into())]).unwrap();
        roll_chances(&mut s);
        // Any Energy card, not a Pokémon.
        let energy = search_options(&s);
        assert!(energy.contains(&Pick::Print(PSYCHIC.into())));
        assert!(energy.contains(&Pick::Print(FIGHTING.into())));
        assert!(!energy.contains(&Pick::Print(HARIYAMA.into())));
        s.answer(&[Pick::Print(PSYCHIC.into())]).unwrap();
        roll_chances(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, ALAKAZAM).len(), 1);
        assert_eq!(in_hand(&s, PSYCHIC).len(), 1);
        assert_eq!(s.state().players[0].hand.len(), hand - 1 + 2);
        assert_checks(&s);
    }

    #[test]
    fn each_search_may_find_nothing() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, HILDA)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        for _ in 0..2 {
            roll_chances(&mut s);
            s.answer(&[]).unwrap();
        }
        roll_chances(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }

    #[test]
    fn with_1_card_left_the_evolution_search_can_take_it_and_the_energy_search_then_finds_nothing() {
        use crate::cards::testing::one_card_left_prints::{HARIYAMA, HILDA};
        let mut s = one_card_left();
        let card = in_hand(&s, HILDA)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(search_options(&s), vec![Pick::Print(HARIYAMA.into())]);
        s.answer(&[Pick::Print(HARIYAMA.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, HARIYAMA).len(), 1);
        assert_checks(&s);
    }

    #[test]
    fn with_1_card_left_the_energy_search_can_take_it_when_the_evolution_search_takes_nothing() {
        // The one card left counts as any unseen card (owner, 2026-11-29): the player picks
        // which search takes it (owner, 2026-12-07).
        use crate::cards::testing::one_card_left_prints::{FIGHTING, HILDA, PSYCHIC};
        let mut s = one_card_left();
        let card = in_hand(&s, HILDA)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[]).unwrap();
        let energy = search_options(&s);
        assert!(energy.contains(&Pick::Print(PSYCHIC.into())));
        assert!(energy.contains(&Pick::Print(FIGHTING.into())));
        s.answer(&[Pick::Print(PSYCHIC.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, PSYCHIC).len(), 1);
        assert_eq!(s.state().players[0].deck.count, 0);
        assert_checks(&s);
    }
}
