// Judge (POR-76): "Each player shuffles their hand into their deck and draws 4 cards."

card! {
    name: "Judge",
    print: "POR-76",
    review: Draft,
    supporter: shuffle_hand_into_deck().each_player().then(draw(4).each_player()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause};
    use crate::game::action::{ChangeKind, DeckPos, Loc, Zone};
    use crate::game::record::Contents;

    const JUDGE: &str = "POR-76";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (FIGHTING.into(), 48),
            (JUDGE.into(), 4),
        ]
    }

    const HAND: [&str; 7] = [MAKUHITA, JUDGE, RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING];

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    #[test]
    fn each_player_shuffles_their_hand_into_their_deck_then_draws_4() {
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &[FIGHTING; 6], RIOLU);
        let judge = in_hand(&s, JUDGE)[0];
        let yours: Vec<_> = s.state().players[0]
            .hand
            .iter()
            .copied()
            .filter(|&id| id != judge)
            .collect();
        let theirs = s.state().players[1].hand.clone();
        assert!(!theirs.is_empty());
        let their_deck = s.state().players[1].deck.size();
        // 60 − 7 in hand − 6 prizes − 1 drawn.
        assert_eq!(s.state().players[0].deck.size(), 46);
        s.submit(Command::PlayCard { card: judge }).unwrap();

        // Your 6 other cards are back in your deck before your draw of 4.
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 4 },
            pool,
            ..
        }) = s.pause().clone()
        else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(pool.iter().map(|(_, n)| n).sum::<u32>(), 52);
        s.call(Outcome::Cards(prints(&[RIOLU, MAKUHITA, FIGHTING, FIGHTING])))
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let changes = last_changes(&s);
        assert_eq!(
            changes[..5],
            [
                ChangeKind::Move {
                    cards: vec![judge],
                    to: to(Zone::Pending)
                },
                ChangeKind::ToDeck {
                    cards: yours,
                    pos: DeckPos::Pool
                },
                ChangeKind::Shuffle { player: 0 },
                ChangeKind::ToDeck {
                    cards: theirs.clone(),
                    pos: DeckPos::Pool
                },
                ChangeKind::Shuffle { player: 1 },
            ]
        );
        assert!(matches!(&changes[5], ChangeKind::Draw { player: 0, cards } if cards.len() == 4));
        assert!(matches!(&changes[6], ChangeKind::Draw { player: 1, cards } if cards.len() == 4));
        assert_eq!(
            changes[7],
            ChangeKind::Move {
                cards: vec![judge],
                to: to(Zone::Discard)
            }
        );
        assert_eq!(changes.len(), 8);
        assert_eq!(s.state().players[0].hand.len(), 4);
        assert_eq!(s.state().players[1].hand.len(), 4);
        assert_eq!(
            s.state().players[1].deck.size(),
            their_deck + theirs.len() as u32 - 4
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_other_card_in_your_hand_it_still_shuffles_and_draws_for_both() {
        // Active Makuhita, 5 Benched Basics, the draw for turn attached: only Judge is left in
        // your hand, but your opponent still has a hand and both decks have cards.
        let hand = [MAKUHITA, MAKUHITA, RIOLU, RIOLU, RIOLU, RIOLU, JUDGE];
        let mut s = your_turn_1_going_second(deck(), &hand, 5, &[FIGHTING; 6], FIGHTING);
        let active = s.state().players[0].active.as_ref().unwrap().stack[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: active,
        })
        .unwrap();
        let judge = in_hand(&s, JUDGE)[0];
        assert_eq!(s.state().players[0].hand, vec![judge]);
        s.submit(Command::PlayCard { card: judge }).unwrap();
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].hand.len(), 4);
        assert_eq!(s.state().players[1].hand.len(), 4);
        assert_checks(&s);
    }
}
