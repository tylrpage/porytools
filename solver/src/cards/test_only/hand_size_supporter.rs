// Hand Size Supporter (TEST-4), test-only: "Draw cards until you have 6 cards in your hand."
// A card that reads the hand's size.

card! {
    name: "Hand Size Supporter",
    print: "TEST-4",
    review: Draft,
    supporter: draw_until(6),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause, Reason};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (RIOLU.into(), 4),
            (FIGHTING.into(), 52),
            (HAND_SIZE_SUPPORTER.into(), 4),
        ]
    }

    /// The draw waiting for its outcome: how many cards.
    fn draw_count(s: &crate::engine::Session) -> u32 {
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count },
            ..
        }) = s.pause()
        else {
            panic!("{:?}", s.pause());
        };
        *count
    }

    #[test]
    fn with_3_other_cards_in_hand_it_draws_3() {
        // Riolu Active, 2 Riolu benched: in hand the Supporter, 3 Energy and the draw for turn.
        let hand = [
            RIOLU,
            RIOLU,
            RIOLU,
            HAND_SIZE_SUPPORTER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1_going_second(deck(), &hand, 2, &[FIGHTING; 6], RIOLU);
        assert_eq!(s.state().players[0].hand.len(), 5);
        let card = in_hand(&s, HAND_SIZE_SUPPORTER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // The Supporter isn't in the hand while it's played: 4 cards, so 2 to reach 6.
        assert_eq!(draw_count(&s), 2);
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), 6);
        assert_checks(&s);
    }

    #[test]
    fn with_6_other_cards_in_hand_it_cant_be_played() {
        // Nothing to draw, which both players can see.
        let hand = [
            RIOLU,
            HAND_SIZE_SUPPORTER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1_going_second(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        assert_eq!(s.state().players[0].hand.len(), 7);
        let card = in_hand(&s, HAND_SIZE_SUPPORTER)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
    }
}
