// Wondrous Patch (PFL-94): "Attach a Basic Psychic Energy card from your discard pile to 1 of
// your Benched Psychic Pokémon."

card! {
    name: "Wondrous Patch",
    print: "PFL-94",
    review: Draft,
    item: attach(Discard, basic_energy().of_type(Psychic), Bench, pokemon().of_type(Psychic)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const PATCH: &str = "PFL-94";
    const MAKUHITA: &str = "MEG-72"; // Fighting
    const ABRA: &str = "MEG-54"; // Psychic
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (ABRA.into(), 4),
            (PATCH.into(), 4),
            (FIGHTING.into(), 24),
            (PSYCHIC.into(), 24),
        ]
    }

    /// Your turn 1 with `hand` (its first card Active, the next `bench` Benched), and these
    /// cards of your hand in your discard pile.
    fn board(hand: &[&str], bench: usize, discarded: &[&str]) -> (Session<'static>, Vec<Id>) {
        let s = your_turn_1(deck(), hand, bench, &[FIGHTING; 6], FIGHTING);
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
    fn attaches_the_chosen_basic_psychic_energy_to_the_chosen_benched_psychic_pokemon() {
        let hand = [MAKUHITA, ABRA, ABRA, MAKUHITA, PATCH, PSYCHIC, PSYCHIC];
        let (mut s, discarded) = board(&hand, 3, &[PSYCHIC, PSYCHIC]);
        let bench: Vec<Id> = s.state().players[0].bench.iter().map(|pk| pk.stack[0]).collect();
        let card = in_hand(&s, PATCH)[0];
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
        // The 2 Benched Abra: not the Benched Makuhita.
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
        let hand = [MAKUHITA, ABRA, PATCH, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let (mut s, discarded) = board(&hand, 1, &[PSYCHIC]);
        let benched = s.state().players[0].bench[0].stack[0];
        let card = in_hand(&s, PATCH)[0];
        // One Energy and one Pokémon: no choice.
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[0].bench[0].attached, vec![discarded[0]]);
        let energy = in_hand(&s, PSYCHIC)[0];
        s.submit(Command::AttachEnergy {
            card: energy,
            onto: benched,
        })
        .unwrap();
        assert_checks(&s);
    }

    #[test]
    fn with_no_basic_psychic_energy_in_the_discard_pile_it_cannot_be_played() {
        let hand = [MAKUHITA, ABRA, PATCH, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
        let (mut s, _) = board(&hand, 1, &[FIGHTING]);
        let card = in_hand(&s, PATCH)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_psychic_pokemon_it_cannot_be_played() {
        // Abra Active, Makuhita Benched.
        let hand = [ABRA, MAKUHITA, PATCH, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let (mut s, _) = board(&hand, 1, &[PSYCHIC]);
        let card = in_hand(&s, PATCH)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
