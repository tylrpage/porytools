// Kieran (PRE-113): "Choose 1: • Switch your Active Pokémon with 1 of your Benched Pokémon.
// • During this turn, attacks used by your Pokémon do 30 more damage to your opponent's Active
// Pokémon ex and Active Pokémon V (before applying Weakness and Resistance)."
// The +30 is damage done (damage step 2), declared and applied in M8; no offered goal reads
// damage yet, so the card is supported (ADR 0006). Pokémon V aren't in Standard (no card in
// cards.json is one), so the target filter is Pokémon ex alone.

card! {
    name: "Kieran",
    print: "PRE-113",
    review: Draft,
    supporter: choose_one([
        switch_active(),
        during_this_turn(damage_done(30).to(opponents_active().that(pokemon().ex()))),
    ]),
}

#[cfg(test)]
mod tests {
    use crate::cards::support::Offered;
    use crate::cards::testing::*;
    use crate::cards::{Review, Status, status, status_against};
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Session};
    use crate::game::action::{ChangeKind, Loc, Zone};
    use crate::game::record::Contents;
    use crate::solver::{GoalKind, Horizon};

    const KIERAN: &str = "PRE-113";
    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const FIGHTING: &str = "MEE-14";
    const PRIZES: [&str; 6] = [FIGHTING; 6];

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 4),
            (RIOLU.into(), 4),
            (FIGHTING.into(), 48),
            (KIERAN.into(), 4),
        ]
    }

    /// Going second (a Supporter can be played), with `bench` Benched Pokémon.
    fn board(bench: usize) -> Session<'static> {
        let hand = [MAKUHITA, RIOLU, MAKUHITA, KIERAN, FIGHTING, FIGHTING, FIGHTING];
        your_turn_1_going_second(deck(), &hand, bench, &PRIZES, FIGHTING)
    }

    fn play_kieran(s: &mut Session) -> u32 {
        let kieran = in_hand(s, KIERAN)[0];
        s.submit(Command::PlayCard { card: kieran }).unwrap();
        kieran
    }

    fn to(zone: Zone) -> Loc {
        Loc { zone, player: None }
    }

    #[test]
    fn with_a_benched_pokemon_both_modes_are_offered() {
        let mut s = board(1);
        play_kieran(&mut s);
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Mode,
                options: vec![Pick::Count(0), Pick::Count(1)],
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
    }

    #[test]
    fn the_first_mode_switches_your_active_with_a_benched_pokemon() {
        let mut s = board(1);
        let riolu = s.state().players[0].bench[0].stack[0];
        let kieran = play_kieran(&mut s);
        s.answer(&[Pick::Count(0)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![kieran],
                    to: to(Zone::Pending)
                },
                ChangeKind::Switch {
                    player: 0,
                    bench: riolu
                },
                ChangeKind::Move {
                    cards: vec![kieran],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack, vec![riolu]);
        assert_checks(&s);
    }

    #[test]
    fn the_second_mode_moves_nothing_on_the_table() {
        let mut s = board(1);
        let active = s.state().players[0].active.as_ref().unwrap().stack.clone();
        let kieran = play_kieran(&mut s);
        s.answer(&[Pick::Count(1)]).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Move {
                    cards: vec![kieran],
                    to: to(Zone::Pending)
                },
                ChangeKind::Move {
                    cards: vec![kieran],
                    to: to(Zone::Discard)
                },
            ]
        );
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack, active);
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_pokemon_only_the_damage_mode_is_offered_so_it_just_runs() {
        // A switch with an empty Bench would do nothing, so that mode isn't offered; the
        // damage mode never does nothing, so Kieran can still be played.
        let mut s = board(0);
        let kieran = in_hand(&s, KIERAN)[0];
        let command = Command::PlayCard { card: kieran };
        let verdict = s.legal_commands().into_iter().find(|(c, _)| *c == command);
        assert_eq!(verdict, Some((command.clone(), Ok(()))));
        s.submit(command).unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(
            !last_changes(&s)
                .iter()
                .any(|c| matches!(c, ChangeKind::Switch { .. }))
        );
        assert_checks(&s);
    }

    #[test]
    fn the_damage_mode_declares_30_more_damage_this_turn_to_the_opponents_active_ex() {
        use crate::cards::dsl::pokemon;
        use crate::engine::continuous::Source;
        use crate::engine::{
            Amount, ContinuousEffect, ContinuousKind, Effect, ModifierKind, Role, Target, Whose,
        };
        let script = super::def().effect.script().unwrap().clone();
        assert_eq!(
            script.steps,
            vec![Effect::Modes(vec![
                vec![Effect::SwitchActive { whose: Whose::Yours }],
                vec![Effect::ThisTurn(Box::new(ContinuousEffect {
                    source: Source::ThisTurn,
                    target: Target {
                        role: Role::OpponentsActive,
                        filter: Some(pokemon().ex()),
                        is: None,
                    },
                    condition: None,
                    holder_is: None,
                    kind: ContinuousKind::Modifier(ModifierKind::DamageDone(Amount::By(30))),
                }))],
            ])]
        );
    }

    #[test]
    fn it_is_supported_against_the_offered_goals_and_unsupported_once_a_goal_reads_damage() {
        let card = cards().of_print(KIERAN).unwrap();
        assert_eq!(status(card), Status::Supported(Review::Draft));
        let with_damage = Offered {
            goals: &[GoalKind::InHand, GoalKind::Damage],
            horizons: &[Horizon::ThisTurn],
        };
        assert_eq!(status_against(card, &with_damage), Status::Unsupported);
    }
}
