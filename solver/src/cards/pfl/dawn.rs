// Dawn (PFL-87): "Search your deck for a Basic Pokémon, a Stage 1 Pokémon, and a Stage 2
// Pokémon, reveal them, and put them into your hand. Then, shuffle your deck."

card! {
    name: "Dawn",
    print: "PFL-87",
    review: Draft,
    supporter: search(Deck, basic_pokemon(), up_to(1), Hand)
        .reveal()
        .then(search(Deck, pokemon().of_stage(Stage1), up_to(1), Hand).reveal())
        .then(search(Deck, pokemon().of_stage(Stage2), up_to(1), Hand).reveal())
        .then(shuffle_deck()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::record::Contents;

    const DAWN: &str = "PFL-87";
    const MAKUHITA: &str = "MEG-72"; // Basic
    const RIOLU: &str = "MEG-76"; // Basic
    const HARIYAMA: &str = "MEG-73"; // Stage 1
    const ALAKAZAM: &str = "MEG-56"; // Stage 2
    const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (HARIYAMA.into(), 4),
            (ALAKAZAM.into(), 4),
            (DRAGAPULT_EX.into(), 4),
            (DAWN.into(), 4),
            (FIGHTING.into(), 36),
        ]
    }

    const HAND: [&str; 7] = [MAKUHITA, DAWN, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];

    /// Your first deck search resolves the Prize cards (all Energy here) before it asks.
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
    fn searches_for_a_basic_a_stage_1_and_a_stage_2_in_turn_and_puts_them_in_the_hand() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, DAWN)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        roll_chances(&mut s);
        // A Basic Pokémon: not the Stage 1 or Stage 2 ones.
        let basics = search_options(&s);
        assert!(basics.contains(&Pick::Print(MAKUHITA.into())));
        assert!(basics.contains(&Pick::Print(RIOLU.into())));
        assert!(!basics.contains(&Pick::Print(HARIYAMA.into())));
        assert!(!basics.contains(&Pick::Print(ALAKAZAM.into())));
        s.answer(&[Pick::Print(RIOLU.into())]).unwrap();
        roll_chances(&mut s);
        // A Stage 1 Pokémon.
        let stage_1 = search_options(&s);
        assert!(!stage_1.is_empty());
        assert!(stage_1.iter().all(|p| *p == Pick::Print(HARIYAMA.into())));
        s.answer(&[Pick::Print(HARIYAMA.into())]).unwrap();
        roll_chances(&mut s);
        // A Stage 2 Pokémon.
        let stage_2 = search_options(&s);
        assert!(stage_2.contains(&Pick::Print(ALAKAZAM.into())));
        assert!(stage_2.contains(&Pick::Print(DRAGAPULT_EX.into())));
        assert!(!stage_2.contains(&Pick::Print(HARIYAMA.into())));
        s.answer(&[Pick::Print(DRAGAPULT_EX.into())]).unwrap();
        roll_chances(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(in_hand(&s, RIOLU).len(), 1);
        assert_eq!(in_hand(&s, HARIYAMA).len(), 1);
        assert_eq!(in_hand(&s, DRAGAPULT_EX).len(), 1);
        // Dawn leaves the hand, three cards come in.
        assert_eq!(s.state().players[0].hand.len(), hand - 1 + 3);
        assert_checks(&s);
    }

    #[test]
    fn each_search_may_find_nothing() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        let hand = s.state().players[0].hand.len();
        let card = in_hand(&s, DAWN)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        for _ in 0..3 {
            roll_chances(&mut s);
            s.answer(&[]).unwrap();
        }
        roll_chances(&mut s);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }
}
