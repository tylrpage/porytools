// Gathering Test Pokémon (TEST-31), test-only. Gather {}: "Put up to 2 Pokémon from your
// discard pile into your hand." An attack's "up to" may take 0 (TPCi Rules Team 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/; owner 2026-12-07), where a Trainer's takes at
// least 1 (Sacred Ash).

card! {
    name: "Gathering Test Pokémon",
    print: "TEST-31",
    review: Draft,
    attack "Gather": search(Discard, pokemon(), up_to(2), Hand),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    /// Going second, Gathering Test Pokémon Active, with these cards of your hand in your
    /// discard pile; it uses Gather.
    fn gathering(discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let deck: Contents = vec![
            (GATHERING_POKEMON.into(), 4),
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (FIGHTING.into(), 48),
        ];
        let hand = [
            GATHERING_POKEMON,
            MAKUHITA,
            RIOLU,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
        let cards: Vec<Id> = discarded.iter().map(|p| in_hand(&s, p)[0]).collect();
        let mut s = with_in_discard(&s, &cards);
        s.submit(Command::Attack { attack: 0 }).unwrap();
        (s, cards)
    }

    #[test]
    fn it_offers_up_to_2_pokemon_from_the_discard_pile_and_may_take_none() {
        let (mut s, cards) = gathering(&[MAKUHITA, RIOLU]);
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: cards.iter().map(|c| Pick::Card(*c)).collect(),
                min: 0,
                max: 2,
                only: Vec::new(),
            })
        );
        s.answer(&[]).unwrap();
        assert_eq!(s.state().players[0].discard, cards);
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_there_it_still_asks() {
        let (mut s, cards) = gathering(&[RIOLU]);
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Card(cards[0])],
                min: 0,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(cards[0])]).unwrap();
        assert!(s.state().players[0].discard.is_empty());
        assert_checks(&s);
    }
}
