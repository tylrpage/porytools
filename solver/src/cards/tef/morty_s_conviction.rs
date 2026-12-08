// Morty's Conviction (TEF-155): "You can use this card only if you discard another card from
// your hand. Draw a card for each of your opponent's Benched Pokémon."

card! {
    name: "Morty's Conviction",
    print: "TEF-155",
    review: Draft,
    supporter: only_if(discard(Hand, 1)).then(draw(1).for_each(opponents_benched_pokemon())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::record::Contents;

    const MORTY: &str = "TEF-155";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![(MAKUHITA.into(), 4), (MORTY.into(), 4), (FIGHTING.into(), 52)]
    }

    /// Your turn 1 going second with `you` in hand, against an opponent with `bench`
    /// Benched Makuhita.
    fn against_a_bench_of(you: &[&str], bench: usize) -> Session<'static> {
        let them = [
            MAKUHITA, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        against(
            1,
            Side {
                deck: deck(),
                hand: you,
                bench: 0,
                prizes: &[FIGHTING; 6],
                draw: FIGHTING,
            },
            Side {
                deck: deck(),
                hand: &them,
                bench,
                prizes: &[FIGHTING; 6],
                draw: FIGHTING,
            },
        )
    }

    const HAND: [&str; 7] = [MAKUHITA, MORTY, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];

    #[test]
    fn discards_another_card_then_draws_a_card_for_each_of_the_opponents_benched_pokemon() {
        let mut s = against_a_bench_of(&HAND, 2);
        let card = in_hand(&s, MORTY)[0];
        let energy = in_hand(&s, FIGHTING);
        let before = s.state().players[0].hand.len();
        s.submit(Command::PlayCard { card }).unwrap();
        // Another card: the 5 Energy in hand, not Morty's Conviction itself.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: energy.iter().map(|c| Pick::Card(*c)).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(energy[0])]).unwrap();
        assert!(
            matches!(
                s.pause(),
                Pause::Chance(Chance {
                    kind: ChanceKind::Cards { player: 0, count: 2 },
                    ..
                })
            ),
            "{:?}",
            s.pause()
        );
        s.roll().unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].discard.contains(&energy[0]));
        // Morty's Conviction and 1 discarded card leave, 2 are drawn.
        assert_eq!(s.state().players[0].hand.len(), before - 2 + 2);
        assert_checks(&s);
    }

    #[test]
    fn with_no_opponents_benched_pokemon_it_cannot_be_played() {
        let mut s = against_a_bench_of(&HAND, 0);
        let card = in_hand(&s, MORTY)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_other_card_in_hand_it_cannot_be_played() {
        // Morty's Conviction is the only card in hand.
        let hand = [MAKUHITA, MORTY, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = against_a_bench_of(&hand, 2);
        // Put the other cards back out of the hand: they sit in the discard pile.
        let others: Vec<_> = s.state().players[0]
            .hand
            .iter()
            .copied()
            .filter(|c| *c != in_hand(&s, MORTY)[0])
            .collect();
        s = with_in_discard(&s, &others);
        let card = in_hand(&s, MORTY)[0];
        assert_eq!(s.state().players[0].hand, vec![card]);
        assert_eq!(s.submit(Command::PlayCard { card }), Err(Reason::ConditionNotMet));
        assert_checks(&s);
    }
}
