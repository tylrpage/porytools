// Switch (30C-127): "Switch your Active Pokémon with 1 of your Benched Pokémon."

card! {
    name: "Switch",
    print: "30C-127",
    review: Draft,
    item: switch_active(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason};
    use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
    use crate::game::record::Contents;

    const SWITCH: &str = "MEG-130";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const BUDEW: &str = "PRE-4";
    const FIGHTING: &str = "MEE-14";

    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (BUDEW.into(), 4),
            (FIGHTING.into(), 44),
            (SWITCH.into(), 4),
        ]
    }

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    #[test]
    fn with_no_benched_pokemon_it_cannot_be_played() {
        let hand = [MAKUHITA, SWITCH, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck(), &hand, 0, &PRIZES, FIGHTING);
        let switch = in_hand(&s, SWITCH)[0];
        let command = Command::PlayCard { card: switch };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Err(Reason::WouldHaveNoEffect))));
        assert_eq!(s.submit(command), Err(Reason::WouldHaveNoEffect));
        assert_checks(&s);
    }

    #[test]
    fn switches_in_the_chosen_benched_pokemon_and_the_old_active_recovers_from_special_conditions() {
        let hand = [MAKUHITA, RIOLU, MAKUHITA, SWITCH, FIGHTING, FIGHTING, FIGHTING];
        let s = your_turn_1(deck(), &hand, 2, &PRIZES, FIGHTING);
        let me = &s.state().players[0];
        let active = me.active.as_ref().unwrap().stack[0];
        let (riolu, makuhita) = (me.bench[0].stack[0], me.bench[1].stack[0]);
        let mut s = with_conditions(&s, active, &[ConditionKind::Poisoned, ConditionKind::Confused]);
        let switch = in_hand(&s, SWITCH)[0];
        s.submit(Command::PlayCard { card: switch }).unwrap();

        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Benched,
                options: vec![Pick::Card(riolu), Pick::Card(makuhita)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![switch],
                    to: to(Zone::Pending)
                },
                ChangeKind::Switch {
                    player: 0,
                    bench: makuhita
                },
                ChangeKind::Move {
                    cards: vec![switch],
                    to: to(Zone::Discard)
                },
            ]
        );
        let me = &s.state().players[0];
        assert_eq!(me.active.as_ref().unwrap().stack, vec![makuhita]);
        let old = me.bench.iter().find(|pk| pk.stack == [active]).unwrap();
        assert_eq!(old.conditions, Default::default());
        assert_checks(&s);
    }

    #[test]
    fn with_1_benched_pokemon_it_switches_that_one_without_a_choice() {
        let hand = [MAKUHITA, RIOLU, SWITCH, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, FIGHTING);
        let riolu = s.state().players[0].bench[0].stack[0];
        let switch = in_hand(&s, SWITCH)[0];
        s.submit(Command::PlayCard { card: switch }).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Switch {
                player: 0,
                bench: riolu
            }
        );
        assert_checks(&s);
    }

    #[test]
    fn switching_is_not_the_turns_retreat() {
        let hand = [MAKUHITA, BUDEW, SWITCH, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
        let mut s = your_turn_1(deck(), &hand, 1, &PRIZES, FIGHTING);
        let makuhita = s.state().players[0].active.as_ref().unwrap().stack[0];
        let switch = in_hand(&s, SWITCH)[0];
        s.submit(Command::PlayCard { card: switch }).unwrap();
        // Budew, now Active, has no Retreat Cost and can still retreat this turn.
        assert_eq!(s.submit(Command::Retreat { to: makuhita }), Ok(()));
        assert_eq!(
            s.state().players[0].active.as_ref().unwrap().stack,
            vec![makuhita]
        );
        assert_checks(&s);
    }
}
