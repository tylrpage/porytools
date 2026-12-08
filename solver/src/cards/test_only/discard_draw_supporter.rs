// Discard Draw Supporter (TEST-16), test-only: "Discard up to 2 Pokémon from your hand, and draw
// 2 cards for each card you discarded in this way." Gwynn's shape, for `discard(Hand, up_to(n))`
// and `draw(n).for_each(card_discarded())`.

card! {
    name: "Discard Draw Supporter",
    print: "TEST-16",
    review: Draft,
    supporter: discard(Hand, up_to(2))
        .of(pokemon())
        .then(draw(2).for_each(card_discarded())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (DISCARD_DRAW_SUPPORTER.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    fn turn_with(hand: &[&str]) -> Session<'static> {
        your_turn_1_going_second(deck(), hand, 0, &[FIGHTING; 6], FIGHTING)
    }

    fn draws(s: &Session, count: u32) -> bool {
        matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: c },
                ..
            }) if *c == count
        )
    }

    const HAND: [&str; 7] = [
        MAKUHITA,
        DISCARD_DRAW_SUPPORTER,
        MAKUHITA,
        RIOLU,
        RIOLU,
        FIGHTING,
        FIGHTING,
    ];

    #[test]
    fn discards_up_to_2_pokemon_and_draws_2_for_each() {
        let mut s = turn_with(&HAND);
        let card = in_hand(&s, DISCARD_DRAW_SUPPORTER)[0];
        let makuhita = in_hand(&s, MAKUHITA)[0];
        let riolus = in_hand(&s, RIOLU);
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: vec![Pick::Card(makuhita), Pick::Card(riolus[0]), Pick::Card(riolus[1])],
                min: 0,
                max: 2,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita), Pick::Card(riolus[1])]).unwrap();
        assert!(draws(&s, 4), "{:?}", s.pause());
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].discard.contains(&makuhita));
        assert_checks(&s);
    }

    #[test]
    fn one_discarded_draws_2() {
        let mut s = turn_with(&HAND);
        let card = in_hand(&s, DISCARD_DRAW_SUPPORTER)[0];
        let riolu = in_hand(&s, RIOLU)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Card(riolu)]).unwrap();
        assert!(draws(&s, 2), "{:?}", s.pause());
        s.roll().unwrap();
        assert_checks(&s);
    }

    #[test]
    fn none_discarded_draws_nothing() {
        let mut s = turn_with(&HAND);
        let card = in_hand(&s, DISCARD_DRAW_SUPPORTER)[0];
        let hand = s.state().players[0].hand.len();
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), hand - 1);
        assert_checks(&s);
    }

    #[test]
    fn with_one_pokemon_in_hand_it_may_still_keep_it() {
        let hand = [
            MAKUHITA,
            DISCARD_DRAW_SUPPORTER,
            RIOLU,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = turn_with(&hand);
        let card = in_hand(&s, DISCARD_DRAW_SUPPORTER)[0];
        let riolu = in_hand(&s, RIOLU)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: vec![Pick::Card(riolu)],
                min: 0,
                max: 1,
                only: Vec::new(),
            })
        );
    }

    #[test]
    fn with_no_pokemon_in_hand_it_cannot_be_played() {
        let hand = [
            MAKUHITA,
            DISCARD_DRAW_SUPPORTER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = turn_with(&hand);
        let card = in_hand(&s, DISCARD_DRAW_SUPPORTER)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
