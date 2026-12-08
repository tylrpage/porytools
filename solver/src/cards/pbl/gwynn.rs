// Gwynn (PBL-78): "Discard up to 2 Pokémon that don't have a Rule Box from your hand, and draw
// 3 cards for each card you discarded in this way. (Pokémon ex, Pokémon V_atk, etc. have Rule
// Boxes.)" It discards at least 1 when there is one (TPCi Rules Team 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/: in a Trainer or an Ability, "up to" is 1 to the
// maximum); with exactly one such Pokémon it is discarded with no choice.

card! {
    name: "Gwynn",
    print: "PBL-78",
    review: Draft,
    supporter: discard(Hand, up_to(2))
        .of(pokemon().without_rule_box())
        .then(draw(3).for_each(card_discarded())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::record::Contents;

    const GWYNN: &str = "PBL-78";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const MEGA_LUCARIO_EX: &str = "MEG-77"; // Has a Rule Box
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (MEGA_LUCARIO_EX.into(), 4),
            (GWYNN.into(), 4),
            (FIGHTING.into(), 44),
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
        GWYNN,
        MAKUHITA,
        RIOLU,
        MEGA_LUCARIO_EX,
        FIGHTING,
        FIGHTING,
    ];

    #[test]
    fn discards_up_to_2_pokemon_without_a_rule_box_and_draws_3_for_each() {
        let mut s = turn_with(&HAND);
        let card = in_hand(&s, GWYNN)[0];
        let makuhita = in_hand(&s, MAKUHITA)[0];
        let riolu = in_hand(&s, RIOLU)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // Not the Mega Lucario ex (a Rule Box) nor the Energy.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: vec![Pick::Card(makuhita), Pick::Card(riolu)],
                min: 1,
                max: 2,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita), Pick::Card(riolu)]).unwrap();
        assert!(draws(&s, 6), "{:?}", s.pause());
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].discard.contains(&makuhita));
        assert!(s.state().players[0].discard.contains(&riolu));
        assert_checks(&s);
    }

    #[test]
    fn one_discarded_draws_3() {
        let mut s = turn_with(&HAND);
        let card = in_hand(&s, GWYNN)[0];
        let riolu = in_hand(&s, RIOLU)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Card(riolu)]).unwrap();
        assert!(draws(&s, 3), "{:?}", s.pause());
        s.roll().unwrap();
        assert_checks(&s);
    }

    #[test]
    fn it_must_discard_at_least_one() {
        let mut s = turn_with(&HAND);
        let card = in_hand(&s, GWYNN)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.answer(&[]), Err(Reason::TooFew));
        assert_checks(&s);
    }

    #[test]
    fn with_only_a_rule_box_pokemon_in_hand_it_cannot_be_played() {
        let hand = [
            MAKUHITA,
            GWYNN,
            MEGA_LUCARIO_EX,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = turn_with(&hand);
        let card = in_hand(&s, GWYNN)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_pokemon_in_hand_it_cannot_be_played() {
        let hand = [MAKUHITA, GWYNN, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = turn_with(&hand);
        let card = in_hand(&s, GWYNN)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
