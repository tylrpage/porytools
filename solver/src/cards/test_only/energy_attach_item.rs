// Energy Attach Item (TEST-17), test-only: "Attach a Basic Fighting Energy card from your
// discard pile to 1 of your Benched Fighting Pokémon." Wondrous Patch's shape, for `attach`.

card! {
    name: "Energy Attach Item",
    print: "TEST-17",
    review: Draft,
    item: attach(Discard, basic_energy().of_type(Fighting), Bench, pokemon().of_type(Fighting)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const MAKUHITA: &str = "MEG-72";
    const ABRA: &str = "MEG-54"; // Psychic
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (ABRA.into(), 4),
            (ENERGY_ATTACH_ITEM.into(), 4),
            (FIGHTING.into(), 24),
            (PSYCHIC.into(), 24),
        ]
    }

    /// Your turn 1 with `hand` (its first card Active, the next `bench` Benched), and these
    /// cards of your hand in your discard pile.
    fn board(hand: &[&str], bench: usize, discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let s = your_turn_1(deck(), hand, bench, &[PSYCHIC; 6], PSYCHIC);
        let mut cards: Vec<Id> = Vec::new();
        for print in discarded {
            let card = in_hand(&s, print)
                .into_iter()
                .find(|c| !cards.contains(c))
                .unwrap();
            cards.push(card);
        }
        (with_in_discard(&s, &cards), cards)
    }

    #[test]
    fn attaches_the_chosen_energy_to_the_chosen_benched_fighting_pokemon() {
        let hand = [
            MAKUHITA,
            MAKUHITA,
            MAKUHITA,
            ABRA,
            ENERGY_ATTACH_ITEM,
            FIGHTING,
            FIGHTING,
        ];
        let (mut s, discarded) = board(&hand, 3, &[FIGHTING, FIGHTING]);
        let bench: Vec<Id> = s.state().players[0].bench.iter().map(|pk| pk.stack[0]).collect();
        let card = in_hand(&s, ENERGY_ATTACH_ITEM)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Search,
                options: vec![Pick::Card(discarded[0]), Pick::Card(discarded[1])],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(discarded[1])]).unwrap();
        // The Benched Makuhita: not Abra (Psychic), not the Active.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Benched,
                options: vec![Pick::Card(bench[0]), Pick::Card(bench[1])],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(bench[1])]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Move {
                cards: vec![discarded[1]],
                to: Loc {
                    zone: Zone::Attached { on: bench[1] },
                    player: None
                }
            }
        );
        assert_eq!(s.state().players[0].bench[1].attached, vec![discarded[1]]);
        assert_checks(&s);
    }

    #[test]
    fn it_is_not_the_turns_energy_attachment() {
        let hand = [
            MAKUHITA,
            MAKUHITA,
            ENERGY_ATTACH_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let (mut s, discarded) = board(&hand, 1, &[FIGHTING]);
        let benched = s.state().players[0].bench[0].stack[0];
        let card = in_hand(&s, ENERGY_ATTACH_ITEM)[0];
        // One Energy and one Pokémon: no choice.
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench[0].attached, vec![discarded[0]]);
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: benched,
        })
        .unwrap();
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_fighting_energy_in_the_discard_pile_it_cannot_be_played() {
        let hand = [
            MAKUHITA,
            MAKUHITA,
            ENERGY_ATTACH_ITEM,
            PSYCHIC,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let (mut s, _) = board(&hand, 1, &[PSYCHIC]);
        let card = in_hand(&s, ENERGY_ATTACH_ITEM)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_fighting_pokemon_it_cannot_be_played() {
        // Makuhita Active, Abra Benched.
        let hand = [
            MAKUHITA,
            ABRA,
            ENERGY_ATTACH_ITEM,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let (mut s, _) = board(&hand, 1, &[FIGHTING]);
        let card = in_hand(&s, ENERGY_ATTACH_ITEM)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
