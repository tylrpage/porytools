// Hand Bottom Item (TEST-19), test-only: "You can use this card only if your opponent has 3 or
// fewer Prize cards remaining. Your opponent shuffles their hand and puts it on the bottom of
// their deck. If they put any cards on the bottom of their deck in this way, they draw 3 cards."
// Special Red Card's text, for `opponent_has_prizes_at_most`, `hand_to_bottom_of_deck`,
// `put_any_in_deck` and `opponent_draws`.

card! {
    name: "Hand Bottom Item",
    print: "TEST-19",
    review: Draft,
    item: provided(opponent_has_prizes_at_most(3))
        .then(hand_to_bottom_of_deck(Opponents))
        .then(when(put_any_in_deck(), opponent_draws(3))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pause, Reason, Session};
    use crate::game::action::{ChangeKind, DeckPos};
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (HAND_BOTTOM_ITEM.into(), 4),
            (FIGHTING.into(), 52),
        ]
    }

    const HAND: [&str; 7] = [
        MAKUHITA,
        HAND_BOTTOM_ITEM,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];

    /// Your turn 1 against the passive opponent, with `prizes` of their Prize cards put into
    /// their hand (a stand-in for Knock Outs) and, if `empty_hand`, their whole hand then put
    /// on the bottom of their deck.
    fn board(prizes: usize, empty_hand: bool) -> Session<'static> {
        let s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
        let taken: Vec<_> = s.state().players[1].prizes[..prizes].to_vec();
        let s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: taken,
                to: crate::game::action::Loc {
                    zone: crate::game::action::Zone::Hand,
                    player: None,
                },
            }],
        );
        if !empty_hand {
            return s;
        }
        let hand = s.state().players[1].hand.clone();
        with_changes(
            &s,
            vec![ChangeKind::ToDeck {
                cards: hand,
                pos: DeckPos::Bottom,
            }],
        )
    }

    #[test]
    fn the_opponents_hand_goes_on_the_bottom_of_their_deck_and_they_draw_3() {
        let mut s = board(3, false);
        let theirs = s.state().players[1].hand.clone();
        assert_eq!(theirs.len(), 7 + 3);
        let card = in_hand(&s, HAND_BOTTOM_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        let changes = last_changes(&s);
        assert_eq!(
            changes[1],
            ChangeKind::ToDeck {
                cards: theirs.clone(),
                pos: DeckPos::BottomGroup
            }
        );
        assert!(
            matches!(&changes[2], ChangeKind::Draw { player: 1, cards } if cards.len() == 3),
            "{changes:?}"
        );
        assert_eq!(s.state().players[1].hand.len(), 3);
        assert_eq!(s.state().players[1].deck.bottom, theirs);
        // Shuffled first: one group, in no order.
        assert_eq!(s.state().players[1].deck.bottom_groups, [theirs.len() as u32]);
        assert_checks(&s);
    }

    #[test]
    fn with_more_than_3_opponents_prize_cards_it_cannot_be_played() {
        let mut s = board(2, false);
        let card = in_hand(&s, HAND_BOTTOM_ITEM)[0];
        assert_eq!(s.submit(Command::PlayCard { card }), Err(Reason::ConditionNotMet));
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_opponents_hand_it_cannot_be_played() {
        let mut s = board(3, true);
        assert!(s.state().players[1].hand.is_empty());
        let card = in_hand(&s, HAND_BOTTOM_ITEM)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
