// Energy Draw 3 Supporter (TEST-11), test-only: "You can use this card only if you discard a
// Basic Fighting Energy card from your hand. Draw 3 cards." A Supporter with a discard filter,
// so the line rules' tests can show its filter stop tracking cards once the turn's Supporter
// is played (ticket M6a 15).

card! {
    name: "Energy Draw 3 Supporter",
    print: "TEST-11",
    review: Draft,
    supporter: only_if(discard(Hand, 1).of(basic_energy().of_type(Fighting))).then(draw(3)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause, Reason};
    use crate::game::record::Contents;

    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";
    const RIOLU: &str = "MEG-76";

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 4),
            (ENERGY_DRAW_3_SUPPORTER.into(), 4),
            (FIGHTING.into(), 4),
            (PSYCHIC.into(), 48),
        ]
    }

    #[test]
    fn it_discards_a_basic_fighting_energy_and_draws_3() {
        let hand = [
            RIOLU,
            ENERGY_DRAW_3_SUPPORTER,
            FIGHTING,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1_going_second(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let card = in_hand(&s, ENERGY_DRAW_3_SUPPORTER)[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert!(
            matches!(
                s.pause(),
                Pause::Chance(Chance {
                    kind: ChanceKind::Cards { player: 0, count: 3 },
                    ..
                })
            ),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert!(s.state().players[0].discard.contains(&energy));
        assert!(s.state().players[0].discard.contains(&card));
        // Riolu went Active: 6 dealt left and the turn's draw, less the two, and 3 drawn.
        assert_eq!(s.state().players[0].hand.len(), 7 - 2 + 3);
        assert_checks(&s);
    }

    #[test]
    fn without_a_basic_fighting_energy_in_hand_it_cannot_be_played() {
        let hand = [
            RIOLU,
            ENERGY_DRAW_3_SUPPORTER,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
            PSYCHIC,
        ];
        let mut s = your_turn_1_going_second(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let card = in_hand(&s, ENERGY_DRAW_3_SUPPORTER)[0];
        assert_eq!(s.submit(Command::PlayCard { card }), Err(Reason::ConditionNotMet));
        assert_checks(&s);
    }
}
