// Festival Grounds (PRE-108): "Each Pokémon that has any Energy attached (both yours and your
// opponent's) recovers from all Special Conditions and can't be affected by any Special
// Conditions." A restriction on each Pokémon in play with Energy attached: it loses its
// Special Conditions in the action that makes the Stadium apply to it (the Stadium played, an
// Energy attached), and a Special Condition put on it does nothing (`docs/engine.md`,
// "Restrictions").

card! {
    name: "Festival Grounds",
    print: "PRE-108",
    review: Draft,
    stadium: no_special_conditions().to(each_pokemon_in_play().that_is(has_energy_attached())),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason, Session};
    use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
    use crate::game::state::Conditions;

    const FESTIVAL_GROUNDS: &str = "PRE-108";
    const EXEGGCUTE: &str = "30C-1"; // Hypnosis {C}: the opponent's Active is now Asleep
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "SCR-81"; // Retreat Cost 1
    const FIGHTING: &str = "MEE-14";
    const GRASS: &str = "MEE-1";

    fn active(s: &Session) -> crate::game::Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn conditions(s: &Session) -> Conditions {
        s.state().players[0].active.as_ref().unwrap().conditions
    }

    fn play_stadium(s: &mut Session) {
        let card = in_hand(s, FESTIVAL_GROUNDS)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    fn retreat(s: &Session) -> Option<Result<(), Reason>> {
        let to = s.state().players[0].bench[0].stack[0];
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Retreat { to })
            .map(|(_, v)| v)
    }

    #[test]
    fn played_it_cures_your_paralyzed_active_with_energy() {
        let s = with_attached_and_hand(RIOLU, &[MAKUHITA], &[FIGHTING], &[FESTIVAL_GROUNDS]);
        let mut s = with_conditions(
            &s,
            active(&s),
            &[ConditionKind::Paralyzed, ConditionKind::Poisoned],
        );
        assert_eq!(retreat(&s), Some(Err(Reason::Paralyzed)));
        play_stadium(&mut s);
        assert_eq!(conditions(&s), Conditions::default());
        assert_eq!(retreat(&s), Some(Ok(())));
        assert_checks(&s);
    }

    #[test]
    fn with_no_energy_it_stays_paralyzed_until_energy_is_attached() {
        let s = with_attached_and_hand(RIOLU, &[MAKUHITA], &[], &[FESTIVAL_GROUNDS, FIGHTING]);
        let mut s = with_conditions(&s, active(&s), &[ConditionKind::Paralyzed]);
        play_stadium(&mut s);
        assert_eq!(conditions(&s).rotation, Some(ConditionKind::Paralyzed));
        assert_eq!(retreat(&s), Some(Err(Reason::Paralyzed)));
        let card = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy {
            card,
            onto: active(&s),
        })
        .unwrap();
        assert_eq!(conditions(&s), Conditions::default());
        // The recovery is part of the attachment's action.
        assert!(last_changes(&s).contains(&ChangeKind::Condition {
            pokemon: active(&s),
            add: None,
            remove: Some(ConditionKind::Paralyzed),
        }));
        assert_checks(&s);
    }

    #[test]
    fn the_opponents_active_with_energy_cant_be_put_to_sleep() {
        let fill = |first: &[&'static str]| {
            let mut h = first.to_vec();
            h.resize(7, MAKUHITA);
            h
        };
        let you = fill(&[EXEGGCUTE, GRASS, FESTIVAL_GROUNDS]);
        let them = fill(&[MAKUHITA, FIGHTING]);
        let s = against(
            1,
            Side {
                deck: vec![
                    (EXEGGCUTE.into(), 1),
                    (GRASS.into(), 1),
                    (FESTIVAL_GROUNDS.into(), 1),
                    (MAKUHITA.into(), 57),
                ],
                hand: &you,
                bench: 0,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
            Side {
                deck: vec![(FIGHTING.into(), 1), (MAKUHITA.into(), 59)],
                hand: &them,
                bench: 0,
                prizes: &[MAKUHITA; 6],
                draw: MAKUHITA,
            },
        );
        let target = opponents_active(&s);
        let energy = s.state().players[1].hand[0];
        assert_eq!(s.state().print_of(energy), Some(FIGHTING));
        let mut s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: vec![energy],
                to: Loc {
                    zone: Zone::Attached { on: target },
                    player: None,
                },
            }],
        );
        let grass = in_hand(&s, GRASS)[0];
        s.submit(Command::AttachEnergy {
            card: grass,
            onto: active(&s),
        })
        .unwrap();
        play_stadium(&mut s);
        assert_eq!(attack(&mut s, 0), []);
        assert_eq!(opponents_conditions(&s), Conditions::default());
        assert_checks(&s);
    }
}
