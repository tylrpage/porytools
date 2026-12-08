// Boss's Orders (ASC-183): "Switch in 1 of your opponent's Benched Pokémon to the Active
// Spot."
// Owner, 2026-11-29: with no Benched Pokémon on the opponent's side it would do nothing, so it
// can't be played: never legal against the passive opponent, and still listed in
// `legal_commands` with that verdict.

card! {
    name: "Boss's Orders",
    print: "ASC-183",
    review: Draft,
    supporter: switch_in_opponents_benched(),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
    use crate::game::record::Contents;

    const BOSS_S_ORDERS: &str = "MEG-114";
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
            (BOSS_S_ORDERS.into(), 4),
        ]
    }

    const HAND: [&str; 7] = [
        MAKUHITA,
        BOSS_S_ORDERS,
        BOSS_S_ORDERS,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];

    fn you() -> Side<'static> {
        Side {
            deck: deck(),
            hand: &HAND,
            bench: 0,
            prizes: &PRIZES,
            draw: FIGHTING,
        }
    }

    /// The opponent: an Active Makuhita and `bench` of Riolu, Budew, Makuhita on the Bench.
    fn them(bench: usize) -> Side<'static> {
        Side {
            deck: deck(),
            hand: &[MAKUHITA, RIOLU, BUDEW, MAKUHITA, FIGHTING, FIGHTING, FIGHTING],
            bench,
            prizes: &PRIZES,
            draw: FIGHTING,
        }
    }

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    #[test]
    fn switches_in_the_chosen_opponents_benched_pokemon_and_their_old_active_recovers_from_special_conditions()
     {
        let s = against(1, you(), them(3));
        let opp = &s.state().players[1];
        let active = opp.active.as_ref().unwrap().stack[0];
        let bench: Vec<_> = opp.bench.iter().map(|pk| pk.stack[0]).collect();
        let mut s = with_conditions(&s, active, &[ConditionKind::Poisoned, ConditionKind::Asleep]);
        let boss = in_hand(&s, BOSS_S_ORDERS)[0];
        s.submit(Command::PlayCard { card: boss }).unwrap();

        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::OpponentsBenched,
                options: bench.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        let budew = bench[1];
        s.answer(&[Pick::Card(budew)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![boss],
                    to: to(Zone::Pending)
                },
                ChangeKind::Switch {
                    player: 1,
                    bench: budew
                },
                ChangeKind::Move {
                    cards: vec![boss],
                    to: to(Zone::Discard)
                },
            ]
        );
        let opp = &s.state().players[1];
        assert_eq!(opp.active.as_ref().unwrap().stack, vec![budew]);
        let old = opp.bench.iter().find(|pk| pk.stack == [active]).unwrap();
        assert_eq!(old.conditions, Default::default());
        assert_eq!(opp.bench.len(), 3);
        // Your own side is untouched.
        assert_eq!(s.state().players[0].bench.len(), 0);
        assert_checks(&s);
    }

    #[test]
    fn with_1_opponents_benched_pokemon_it_switches_that_one_in_without_a_choice() {
        let mut s = against(1, you(), them(1));
        let riolu = s.state().players[1].bench[0].stack[0];
        let boss = in_hand(&s, BOSS_S_ORDERS)[0];
        s.submit(Command::PlayCard { card: boss }).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s)[1],
            ChangeKind::Switch {
                player: 1,
                bench: riolu
            }
        );
        assert_eq!(s.state().players[1].active.as_ref().unwrap().stack, vec![riolu]);
        assert_checks(&s);
    }

    fn verdict(s: &Session, card: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, verdict)| verdict)
    }

    #[test]
    fn with_no_opponents_benched_pokemon_it_cannot_be_played() {
        // Your own Bench doesn't count.
        let you = Side {
            bench: 1,
            hand: &[
                MAKUHITA,
                MAKUHITA,
                BOSS_S_ORDERS,
                FIGHTING,
                FIGHTING,
                FIGHTING,
                FIGHTING,
            ],
            ..you()
        };
        let mut s = against(1, you, them(0));
        let boss = in_hand(&s, BOSS_S_ORDERS)[0];
        assert_eq!(verdict(&s, boss), Some(Err(Reason::WouldHaveNoEffect)));
        assert_eq!(
            s.submit(Command::PlayCard { card: boss }),
            Err(Reason::WouldHaveNoEffect)
        );
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn against_the_passive_opponent_it_is_never_offered_as_legal() {
        // The passive opponent never has Benched Pokémon (until cheats add some).
        let mut s = your_turn_1_going_second(deck(), &HAND, 0, &PRIZES, FIGHTING);
        assert!(s.state().players[1].bench.is_empty());
        for boss in in_hand(&s, BOSS_S_ORDERS) {
            assert_eq!(verdict(&s, boss), Some(Err(Reason::WouldHaveNoEffect)));
            assert_eq!(
                s.submit(Command::PlayCard { card: boss }),
                Err(Reason::WouldHaveNoEffect)
            );
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    // It's a Supporter: one per turn, and not on the first player's turn 1.

    #[test]
    fn going_first_it_cannot_be_played_on_turn_1() {
        let mut s = against(0, you(), them(2));
        let boss = in_hand(&s, BOSS_S_ORDERS)[0];
        assert_eq!(verdict(&s, boss), Some(Err(Reason::FirstTurnGoingFirst)));
        assert_eq!(
            s.submit(Command::PlayCard { card: boss }),
            Err(Reason::FirstTurnGoingFirst)
        );
    }

    #[test]
    fn it_is_the_turns_supporter() {
        let mut s = against(1, you(), them(2));
        let [first, second] = in_hand(&s, BOSS_S_ORDERS)[..] else {
            panic!("2 in hand");
        };
        assert_eq!(verdict(&s, first), Some(Ok(())));
        s.submit(Command::PlayCard { card: first }).unwrap();
        let bench = s.state().players[1].bench[0].stack[0];
        s.answer(&[Pick::Card(bench)]).unwrap();

        // The opponent still has 2 Benched Pokémon, but it's the turn's second Supporter.
        assert_eq!(s.state().players[1].bench.len(), 2);
        assert_eq!(verdict(&s, second), Some(Err(Reason::SupporterAlreadyPlayed)));
        assert_eq!(
            s.submit(Command::PlayCard { card: second }),
            Err(Reason::SupporterAlreadyPlayed)
        );
        assert_checks(&s);
    }
}
