// Draw 4 Supporter (TEST-5), test-only: "Shuffle your hand into your deck. Then, draw 4
// cards." Lillie's Determination's shape with a smaller draw.

card! {
    name: "Draw 4 Supporter",
    print: "TEST-5",
    review: Draft,
    supporter: shuffle_hand_into_deck().then(draw(4)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Pause};
    use crate::game::record::Contents;

    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    #[test]
    fn shuffles_the_rest_of_the_hand_into_the_deck_then_draws_4() {
        let deck: Contents = vec![
            (RIOLU.into(), 4),
            (FIGHTING.into(), 52),
            (DRAW_4_SUPPORTER.into(), 4),
        ];
        let hand = [
            RIOLU,
            DRAW_4_SUPPORTER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let mut s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], RIOLU);
        // 60 − 7 in hand − 6 prizes − 1 drawn.
        assert_eq!(s.state().players[0].deck.size(), 46);
        let card = in_hand(&s, DRAW_4_SUPPORTER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // The 6 other cards are back in the deck before the draw.
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count },
            pool,
            ..
        }) = s.pause()
        else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(*count, 4);
        assert_eq!(pool.iter().map(|(_, n)| n).sum::<u32>(), 52);
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), 4);
        assert_eq!(s.state().players[0].discard, vec![card]);
        assert_checks(&s);
    }
}
