// Strange Timepiece (MEG-128): "Devolve 1 of your evolved Psychic Pokémon by putting any number
// of Evolution cards on it into your hand. (That Pokémon can't evolve this turn.)"
// Owner ruling (2026-12-04): devolving removes Special Conditions.

card! {
    name: "Strange Timepiece",
    print: "MEG-128",
    review: Draft,
    item: devolve(pokemon().of_type(Psychic)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
    use crate::game::record::Contents;
    use crate::game::state::Conditions;

    const TIMEPIECE: &str = "MEG-128";
    const MAKUHITA: &str = "MEG-72";
    const HARIYAMA: &str = "MEG-73"; // Stage 1 Fighting, from Makuhita
    const ABRA: &str = "MEG-54"; // Basic Psychic
    const KADABRA: &str = "MEG-55"; // Stage 1 Psychic, from Abra
    const STAGE_2: &str = BLANK_STAGE_2; // test-only, evolves from Kadabra, no Ability
    const PSYCHIC: &str = "MEE-5";

    fn deck() -> Contents {
        vec![
            (ABRA.into(), 4),
            (KADABRA.into(), 4),
            (STAGE_2.into(), 4),
            (MAKUHITA.into(), 4),
            (HARIYAMA.into(), 4),
            (TIMEPIECE.into(), 4),
            (PSYCHIC.into(), 36),
        ]
    }

    /// Evolves your Active with `print` from your hand, declining Psychic Draw if it asks.
    fn evolve(s: &mut Session, print: &str) {
        let card = in_hand(s, print)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::Evolve { card, onto }).unwrap();
        if matches!(s.pause(), Pause::Choice(_)) {
            s.answer(&[]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    /// Your turn 3 (going first), Abra Active, evolved into Kadabra on turn 2 and into
    /// the Stage 2 now; a second Kadabra and the Timepiece in hand.
    fn stage_2_active() -> (Session<'static>, [Id; 3]) {
        let hand = [ABRA, KADABRA, KADABRA, STAGE_2, TIMEPIECE, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let abra = s.state().players[0].active.as_ref().unwrap().stack[0];
        next_turn(&mut s, PSYCHIC);
        let kadabra = in_hand(&s, KADABRA)[0];
        evolve(&mut s, KADABRA);
        next_turn(&mut s, PSYCHIC);
        let stage_2 = in_hand(&s, STAGE_2)[0];
        evolve(&mut s, STAGE_2);
        (s, [abra, kadabra, stage_2])
    }

    #[test]
    fn devolves_to_the_chosen_card_putting_the_evolution_cards_above_it_into_the_hand() {
        let (s, [abra, kadabra, stage_2]) = stage_2_active();
        let mut s = with_conditions(&s, abra, &[ConditionKind::Poisoned, ConditionKind::Confused]);
        let card = in_hand(&s, TIMEPIECE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        // How far it devolves, top first.
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Devolve,
                options: vec![Pick::Card(kadabra), Pick::Card(abra)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(abra)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Move {
                cards: vec![stage_2, kadabra],
                to: Loc {
                    zone: Zone::Hand,
                    player: None
                }
            }
        );
        let active = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(active.stack, vec![abra]);
        // Devolving removes Special Conditions (owner, 2026-12-04).
        assert_eq!(active.conditions, Conditions::default());
        assert!(s.state().players[0].hand.contains(&kadabra));
        assert!(s.state().players[0].hand.contains(&stage_2));
        assert_checks(&s);
    }

    #[test]
    fn it_may_leave_a_stage_1_on_the_pokemon() {
        let (mut s, [abra, kadabra, stage_2]) = stage_2_active();
        let card = in_hand(&s, TIMEPIECE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Card(kadabra)]).unwrap();
        let active = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(active.stack, vec![abra, kadabra]);
        assert!(s.state().players[0].hand.contains(&stage_2));
        assert_checks(&s);
    }

    #[test]
    fn the_devolved_pokemon_cannot_evolve_this_turn_but_can_next_turn() {
        let (mut s, [abra, _, _]) = stage_2_active();
        let card = in_hand(&s, TIMEPIECE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        s.answer(&[Pick::Card(abra)]).unwrap();
        let kadabra = in_hand(&s, KADABRA)[0];
        let evolve = Command::Evolve {
            card: kadabra,
            onto: abra,
        };
        assert_eq!(s.submit(evolve.clone()), Err(Reason::DevolvedThisTurn));
        next_turn(&mut s, PSYCHIC);
        s.submit(evolve).unwrap();
        assert_checks(&s);
    }

    #[test]
    fn a_stage_1_devolves_to_its_basic_with_no_choice() {
        let hand = [ABRA, KADABRA, TIMEPIECE, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let kadabra = in_hand(&s, KADABRA)[0];
        evolve(&mut s, KADABRA);
        let card = in_hand(&s, TIMEPIECE)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].hand.contains(&kadabra));
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack.len(), 1);
        assert_checks(&s);
    }

    #[test]
    fn an_evolved_pokemon_that_is_not_psychic_is_not_a_target() {
        // Hariyama (Fighting) is evolved, but only Psychic Pokémon qualify.
        let hand = [MAKUHITA, HARIYAMA, TIMEPIECE, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        next_turn(&mut s, PSYCHIC);
        let makuhita = s.state().players[0].active.as_ref().unwrap().stack[0];
        let hariyama = in_hand(&s, HARIYAMA)[0];
        s.submit(Command::Evolve {
            card: hariyama,
            onto: makuhita,
        })
        .unwrap();
        let card = in_hand(&s, TIMEPIECE)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }

    #[test]
    fn with_no_evolved_psychic_pokemon_it_cannot_be_played() {
        let hand = [ABRA, TIMEPIECE, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
        let mut s = your_turn_1(deck(), &hand, 0, &[PSYCHIC; 6], PSYCHIC);
        let card = in_hand(&s, TIMEPIECE)[0];
        assert_eq!(
            s.submit(Command::PlayCard { card }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_checks(&s);
    }
}
