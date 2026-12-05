// Lillie's Determination (ASC-192): "Shuffle your hand into your deck. Then, draw 6 cards. If
// you have exactly 6 Prize cards remaining, draw 8 cards instead."
// Owner, 2026-11-28: it would do nothing, so can't be played, only with no other card in hand
// and an empty deck.

card! {
    name: "Lillie's Determination",
    print: "ASC-192",
    review: Draft,
    supporter: shuffle_hand_into_deck().then(draw(6).instead(8, prizes_remaining(6))),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};
    use crate::game::record::Contents;

    const LILLIES_DETERMINATION: &str = "MEG-119";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (FIGHTING.into(), 48),
            (LILLIES_DETERMINATION.into(), 4),
        ]
    }

    const HAND: [&str; 7] = [
        MAKUHITA,
        LILLIES_DETERMINATION,
        RIOLU,
        RIOLU,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    /// The pending draw: how many cards, from what pool.
    fn draw_chance(s: &crate::engine::Session) -> (u32, u32) {
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count },
            pool,
            ..
        }) = s.pause()
        else {
            panic!("{:?}", s.pause());
        };
        (*count, pool.iter().map(|(_, n)| n).sum())
    }

    #[test]
    fn shuffles_the_rest_of_the_hand_into_the_deck_then_draws_8_with_6_prizes_left() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &PRIZES, RIOLU);
        let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
        let others: Vec<_> = s.state().players[0]
            .hand
            .iter()
            .copied()
            .filter(|&id| id != lillie)
            .collect();
        // Your opening hand without your Active, plus the draw for turn.
        assert_eq!(others.len(), 6);
        // 60 − 7 in hand − 6 prizes − 1 drawn.
        assert_eq!(s.state().players[0].deck.size(), 46);
        s.submit(Command::PlayCard { card: lillie }).unwrap();

        // The 6 other cards are back in the deck before the draw.
        assert_eq!(draw_chance(&s), (8, 52));
        assert!(s.state().players[0].hand.is_empty());
        s.call(Outcome::Cards(prints(&[
            RIOLU, RIOLU, RIOLU, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ])))
        .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let changes = last_changes(&s);
        assert_eq!(
            changes[..3],
            [
                ChangeKind::Move {
                    cards: vec![lillie],
                    to: to(Zone::Pending)
                },
                ChangeKind::ToDeck {
                    cards: others,
                    pos: DeckPos::Pool
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert!(matches!(&changes[3], ChangeKind::Draw { player: 0, cards } if cards.len() == 8));
        assert_eq!(
            changes[4],
            ChangeKind::Move {
                cards: vec![lillie],
                to: to(Zone::Discard)
            }
        );
        assert_eq!(changes.len(), 5);
        assert_eq!(s.state().players[0].hand.len(), 8);
        assert_eq!(s.state().players[0].deck.size(), 44);
        assert_eq!(s.state().players[0].discard, vec![lillie]);
        assert_checks(&s);
    }

    #[test]
    fn draws_6_with_5_prizes_left() {
        let s = your_turn_1_going_second(deck(), &HAND, 0, &PRIZES, RIOLU);
        let mut s = after_taking_a_prize(s);
        assert_eq!(s.state().players[0].prizes.len(), 5);
        let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
        s.submit(Command::PlayCard { card: lillie }).unwrap();

        // The 7 other cards (with the Prize card) are back: 46 + 7.
        assert_eq!(draw_chance(&s), (6, 53));
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), 6);
        assert_checks(&s);
    }

    #[test]
    fn with_no_other_card_in_hand_it_still_shuffles_the_deck_then_draws() {
        // Active Makuhita, 5 Benched Basics, the draw for turn attached: only Lillie's is left.
        let hand = [
            MAKUHITA,
            MAKUHITA,
            RIOLU,
            RIOLU,
            RIOLU,
            RIOLU,
            LILLIES_DETERMINATION,
        ];
        let mut s = your_turn_1_going_second(deck(), &hand, 5, &PRIZES, FIGHTING);
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: active,
        })
        .unwrap();
        let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
        assert_eq!(s.state().players[0].hand, vec![lillie]);
        s.submit(Command::PlayCard { card: lillie }).unwrap();

        assert_eq!(draw_chance(&s), (8, 46));
        s.roll().unwrap();
        let changes = last_changes(&s);
        assert_eq!(
            changes[..2],
            [
                ChangeKind::Move {
                    cards: vec![lillie],
                    to: to(Zone::Pending)
                },
                ChangeKind::Shuffle { player: 0 },
            ]
        );
        assert!(matches!(&changes[2], ChangeKind::Draw { player: 0, cards } if cards.len() == 8));
        assert_checks(&s);
    }

    fn verdict(s: &Session, card: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, verdict)| verdict)
    }

    // The rulebook: one Supporter per turn, and the player going first can't play one on
    // their first turn.

    #[test]
    fn going_first_cannot_play_a_supporter_on_turn_1() {
        let mut s = your_turn_1(deck(), &HAND, 0, &PRIZES, RIOLU);
        let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
        assert_eq!(verdict(&s, lillie), Some(Err(Reason::FirstTurnGoingFirst)));
        assert_eq!(
            s.submit(Command::PlayCard { card: lillie }),
            Err(Reason::FirstTurnGoingFirst)
        );
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn a_second_supporter_in_a_turn_is_rejected() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &PRIZES, RIOLU);
        let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
        assert_eq!(verdict(&s, lillie), Some(Ok(())));
        s.submit(Command::PlayCard { card: lillie }).unwrap();
        s.call(Outcome::Cards(prints(&[
            LILLIES_DETERMINATION,
            RIOLU,
            MAKUHITA,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ])))
        .unwrap();

        let second = in_hand(&s, LILLIES_DETERMINATION)[0];
        assert_eq!(verdict(&s, second), Some(Err(Reason::SupporterAlreadyPlayed)));
        assert_eq!(
            s.submit(Command::PlayCard { card: second }),
            Err(Reason::SupporterAlreadyPlayed)
        );
        assert_eq!(s.pause(), &Pause::Commands(0));
    }
}
