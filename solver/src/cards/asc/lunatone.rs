// Lunatone (ASC-105), Ability Lunar Cycle: "Once during your turn, if you have Solrock in
// play, you may discard a Basic Fighting Energy card from your hand in order to use this
// Ability. Draw 3 cards. You can't use more than 1 Lunar Cycle Ability each turn." Its
// attack, Power Gem, has no text.
// Owner, 2026-12-02: with two Lunatone in play, still one Lunar Cycle a turn.

card! {
    name: "Lunatone",
    print: "ASC-105",
    review: Draft,
    ability: once_per_turn(
        provided(in_play_named("Solrock"))
            .only_if(discard(Hand, 1).of(basic_energy().of_type(Fighting)))
            .then(draw(3)),
    )
    .only_one_per_turn_named("Lunar Cycle"),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{
        Chance, ChanceKind, Choice, ChoiceKind, Command, Outcome, Pause, Pick, Reason, Session,
    };
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const LUNATONE: &str = "MEG-74";
    const SOLROCK: &str = "MEG-75";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";
    const PSYCHIC: &str = "MEE-5";

    const PRIZES: [&str; 6] = [PSYCHIC; 6];

    fn deck() -> Contents {
        vec![
            (LUNATONE.into(), 2),
            (SOLROCK.into(), 2),
            (MAKUHITA.into(), 1),
            (FIGHTING.into(), 4),
            (PSYCHIC.into(), 51),
        ]
    }

    /// Your Pokémon in play by their bottom card: the Active, then the Bench.
    fn in_play(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
    }

    fn verdict(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, verdict)| verdict)
    }

    fn is_draw_3(pause: &Pause) -> bool {
        matches!(
            pause,
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: 3 },
                ..
            })
        )
    }

    #[test]
    fn with_solrock_in_play_it_discards_the_chosen_basic_fighting_energy_and_draws_3() {
        let hand = [LUNATONE, SOLROCK, FIGHTING, FIGHTING, MAKUHITA, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, PSYCHIC);
        let lunatone = in_play(&s)[0];
        let energy = in_hand(&s, FIGHTING);
        assert_eq!(verdict(&s, lunatone), Some(Ok(())));
        s.submit(Command::UseAbility { pokemon: lunatone }).unwrap();

        // Only the Basic Fighting Energy: not Makuhita or the Psychic Energy.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: energy.iter().map(|&id| Pick::Card(id)).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        assert_eq!(
            s.answer(&[Pick::Card(in_hand(&s, MAKUHITA)[0])]),
            Err(Reason::NotAnOption)
        );
        s.answer(&[Pick::Card(energy[1])]).unwrap();
        assert!(is_draw_3(s.pause()), "{:?}", s.pause());
        s.call(Outcome::Cards(prints(&[LUNATONE, PSYCHIC, FIGHTING])))
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: lunatone
            }
        );
        let changes = last_changes(&s);
        assert_eq!(
            changes[0],
            ChangeKind::Move {
                cards: vec![energy[1]],
                to: Loc {
                    zone: Zone::Discard,
                    player: None
                }
            }
        );
        assert!(matches!(&changes[1], ChangeKind::Draw { player: 0, cards } if cards.len() == 3));
        assert_eq!(changes.len(), 2);
        assert_eq!(s.state().players[0].discard, vec![energy[1]]);
        assert_checks(&s);
    }

    #[test]
    fn with_one_basic_fighting_energy_in_hand_it_is_discarded_without_a_choice() {
        let hand = [LUNATONE, SOLROCK, FIGHTING, MAKUHITA, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, PSYCHIC);
        let lunatone = in_play(&s)[0];
        let energy = in_hand(&s, FIGHTING)[0];
        s.submit(Command::UseAbility { pokemon: lunatone }).unwrap();

        assert!(is_draw_3(s.pause()), "{:?}", s.pause());
        s.call(Outcome::Cards(prints(&[PSYCHIC; 3]))).unwrap();
        assert_eq!(s.state().players[0].discard, vec![energy]);
        assert_checks(&s);
    }

    #[test]
    fn without_solrock_in_play_it_cannot_be_used() {
        // Solrock in hand isn't in play.
        let hand = [LUNATONE, MAKUHITA, SOLROCK, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, PSYCHIC);
        let lunatone = in_play(&s)[0];
        assert_eq!(verdict(&s, lunatone), Some(Err(Reason::ConditionNotMet)));
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: lunatone }),
            Err(Reason::ConditionNotMet)
        );

        // Benched, it can.
        let solrock = in_hand(&s, SOLROCK)[0];
        s.submit(Command::PlayBasic { card: solrock }).unwrap();
        assert_eq!(verdict(&s, lunatone), Some(Ok(())));
        assert_checks(&s);
    }

    #[test]
    fn without_a_basic_fighting_energy_in_hand_it_cannot_be_used() {
        let hand = [LUNATONE, SOLROCK, MAKUHITA, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, PSYCHIC);
        let lunatone = in_play(&s)[0];
        assert_eq!(verdict(&s, lunatone), Some(Err(Reason::ConditionNotMet)));
        let nodes = s.record().nodes.len();
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: lunatone }),
            Err(Reason::ConditionNotMet)
        );
        assert_eq!(s.record().nodes.len(), nodes);
        assert_checks(&s);
    }

    #[test]
    fn with_an_empty_deck_it_cannot_be_used() {
        // 14 cards: 7 in hand, 6 prizes and the draw for turn.
        let deck: Contents = vec![
            (LUNATONE.into(), 1),
            (SOLROCK.into(), 1),
            (FIGHTING.into(), 2),
            (PSYCHIC.into(), 10),
        ];
        let hand = [LUNATONE, SOLROCK, FIGHTING, FIGHTING, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck, &hand, 1, &PRIZES, PSYCHIC);
        assert_eq!(s.state().players[0].deck.size(), 0);
        let lunatone = in_play(&s)[0];
        assert_eq!(verdict(&s, lunatone), Some(Err(Reason::WouldHaveNoEffect)));
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: lunatone }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_two_lunatone_in_play_only_one_lunar_cycle_a_turn() {
        let hand = [LUNATONE, LUNATONE, SOLROCK, FIGHTING, FIGHTING, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 2, &PRIZES, PSYCHIC);
        let [first, second, _] = in_play(&s)[..] else {
            panic!()
        };
        assert_eq!(verdict(&s, second), Some(Ok(())));
        s.submit(Command::UseAbility { pokemon: first }).unwrap();
        s.answer(&[Pick::Card(in_hand(&s, FIGHTING)[0])]).unwrap();
        s.call(Outcome::Cards(prints(&[PSYCHIC; 3]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));

        // A Basic Fighting Energy is still in hand, and Solrock in play.
        assert_eq!(in_hand(&s, FIGHTING).len(), 1);
        assert_eq!(verdict(&s, second), Some(Err(Reason::NamedAbilityUsed)));
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: second }),
            Err(Reason::NamedAbilityUsed)
        );
        assert_eq!(verdict(&s, first), Some(Err(Reason::AbilityAlreadyUsed)));

        // Your next turn, again.
        next_turn(&mut s, PSYCHIC);
        assert_eq!(verdict(&s, second), Some(Ok(())));
        assert_checks(&s);
    }
}
