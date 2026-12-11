// Flutter Mane (PRE-43), Ability Midnight Fluttering: "As long as this Pokémon is in the Active
// Spot, your opponent's Active Pokémon has no Abilities, except for Midnight Fluttering." A
// restriction worked out first, with the other Ability removers (`docs/engine.md`,
// "Restrictions").
// Attack Hex Hurl {C}{C}{C}, 90: "Put 2 damage counters on your opponent's Benched Pokémon in
// any way you like." Damage counters placed by an effect skip the damage order; "prevent all
// effects of attacks" on a Benched Pokémon stops those on it (`docs/engine.md`, "Knock Outs,
// prizes and attacks (M8)").

card! {
    name: "Flutter Mane",
    print: "PRE-43",
    review: Draft,
    continuous: no_abilities_except("Midnight Fluttering")
        .to(opponents_active())
        .while_holder(in_the_active_spot()),
    attack "Hex Hurl": damage_counters(2, on_opponents_benched_in_any_way()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

    const FLUTTER_MANE: &str = "PRE-43";
    const MAKUHITA: &str = "MEG-72";

    fn ability(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, v)| v)
    }

    fn yours(s: &Session) -> Vec<Id> {
        let me = &s.state().players[0];
        me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect()
    }

    #[test]
    fn their_active_flutter_mane_removes_your_actives_ability_but_not_your_benched_pokemons() {
        let s = facing(&[DRAW_2_POKEMON, DRAW_2_POKEMON], 1, &[FLUTTER_MANE], 0);
        let [active, benched] = yours(&s)[..] else {
            panic!()
        };
        assert_eq!(ability(&s, active), Some(Err(Reason::AbilitiesRemoved)));
        assert_eq!(
            s.clone().submit(Command::UseAbility { pokemon: active }),
            Err(Reason::AbilitiesRemoved)
        );
        assert_eq!(ability(&s, benched), Some(Ok(())));
    }

    #[test]
    fn on_their_bench_it_removes_nothing() {
        let s = facing(&[DRAW_2_POKEMON], 0, &[MAKUHITA, FLUTTER_MANE], 1);
        assert_eq!(ability(&s, yours(&s)[0]), Some(Ok(())));
    }

    #[test]
    fn your_active_flutter_mane_leaves_your_own_pokemon_alone() {
        let s = facing(&[FLUTTER_MANE, DRAW_2_POKEMON], 1, &[MAKUHITA], 0);
        assert_eq!(ability(&s, yours(&s)[1]), Some(Ok(())));
    }

    #[test]
    fn two_flutter_mane_facing_each_other_both_keep_midnight_fluttering() {
        // Each spares Midnight Fluttering, so neither removes the other: no cycle, and your
        // Benched Pokémon's Ability still works.
        let s = facing(&[FLUTTER_MANE, DRAW_2_POKEMON], 1, &[FLUTTER_MANE], 0);
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(ability(&s, yours(&s)[1]), Some(Ok(())));
    }

    mod hex_hurl {
        use super::*;

        const KANGASKHAN: &str = "MEG-104"; // Mega Kangaskhan ex, Basic, 300 HP, no Weakness
        const BUDEW: &str = "ASC-16"; // 30 HP
        const PSYCHIC: &str = "MEE-5";
        const MIST: &str = "TEF-161";
        const HEX_HURL: u8 = 0;

        /// Going second, Flutter Mane Active with {C}{C}{C} against Mega Kangaskhan ex, `bench` of theirs
        /// on their Bench (and `extra` in their hand).
        fn ready(bench: &[&'static str], extra: &[&'static str]) -> Session<'static> {
            let mut theirs = vec![KANGASKHAN];
            theirs.extend_from_slice(bench);
            theirs.extend_from_slice(extra);
            let s = facing_going_second(
                &[FLUTTER_MANE, PSYCHIC, PSYCHIC, PSYCHIC],
                0,
                &theirs,
                bench.len(),
            );
            with_on_active(&s, 0, &[PSYCHIC, PSYCHIC, PSYCHIC])
        }

        fn benched(s: &Session) -> Vec<Id> {
            s.state().players[1].bench.iter().map(|pk| pk.stack[0]).collect()
        }

        /// The changes of the attack's node.
        fn hex_hurl(s: &mut Session, picks: Option<&[Id]>) -> Vec<ChangeKind> {
            let at = s.record().nodes.len();
            s.submit(Command::Attack { attack: HEX_HURL }).unwrap();
            if let Some(picks) = picks {
                let picks: Vec<Pick> = picks.iter().map(|&id| Pick::Card(id)).collect();
                s.answer(&picks).unwrap();
            }
            let node = &s.record().nodes[at];
            assert!(matches!(node.action.kind, ActionKind::Attack { .. }));
            node.action.changes.iter().map(|c| c.kind.clone()).collect()
        }

        fn damage(pokemon: Id, amount: u32) -> ChangeKind {
            ChangeKind::Damage { pokemon, amount }
        }

        fn counters(pokemon: Id, count: u32) -> ChangeKind {
            ChangeKind::Counters { pokemon, count }
        }

        #[test]
        fn each_counter_is_one_pick_of_a_benched_pokemon_in_one_choice() {
            let mut s = ready(&[MAKUHITA, MAKUHITA], &[]);
            let [a, b] = benched(&s)[..] else { panic!() };
            s.submit(Command::Attack { attack: HEX_HURL }).unwrap();
            assert_eq!(
                s.pause(),
                &Pause::Choice(Choice {
                    player: 0,
                    kind: ChoiceKind::InPlay,
                    options: vec![Pick::Card(a), Pick::Card(b), Pick::Card(a), Pick::Card(b)],
                    min: 2,
                    max: 2,
                    only: Vec::new(),
                })
            );
        }

        #[test]
        fn both_counters_on_one_benched_pokemon_after_the_90_damage() {
            let mut s = ready(&[MAKUHITA, MAKUHITA], &[]);
            let target = opponents_active(&s);
            let [a, _] = benched(&s)[..] else { panic!() };
            assert_eq!(
                hex_hurl(&mut s, Some(&[a, a])),
                [damage(target, 90), counters(a, 2)]
            );
            assert_checks(&s);
        }

        #[test]
        fn one_counter_on_each_of_two_benched_pokemon() {
            let mut s = ready(&[MAKUHITA, MAKUHITA], &[]);
            let target = opponents_active(&s);
            let [a, b] = benched(&s)[..] else { panic!() };
            assert_eq!(
                hex_hurl(&mut s, Some(&[b, a])),
                [damage(target, 90), counters(a, 1), counters(b, 1)]
            );
            assert_checks(&s);
        }

        #[test]
        fn with_one_benched_pokemon_both_go_on_it_without_a_choice() {
            let mut s = ready(&[MAKUHITA], &[]);
            let target = opponents_active(&s);
            let [a] = benched(&s)[..] else { panic!() };
            assert_eq!(hex_hurl(&mut s, None), [damage(target, 90), counters(a, 2)]);
            assert_eq!(s.state().players[1].bench[0].counters, 2);
            assert_checks(&s);
        }

        #[test]
        fn with_no_benched_pokemon_it_does_only_its_damage() {
            let mut s = ready(&[], &[]);
            let target = opponents_active(&s);
            assert_eq!(hex_hurl(&mut s, None), [damage(target, 90)]);
            assert_checks(&s);
        }

        /// Their Benched Pokémon with `card` from their hand attached, by hand.
        fn attached_to_benched(s: &Session, card: &str, on: Id) -> Session<'static> {
            let state = s.state();
            let id = *state.players[1]
                .hand
                .iter()
                .find(|&&id| state.print_of(id) == Some(card))
                .unwrap();
            with_changes(
                s,
                vec![ChangeKind::Move {
                    cards: vec![id],
                    to: Loc {
                        zone: Zone::Attached { on },
                        player: None,
                    },
                }],
            )
        }

        #[test]
        fn mist_energy_on_a_benched_pokemon_stops_the_counters_put_on_it() {
            let s = ready(&[MAKUHITA, MAKUHITA], &[MIST]);
            let target = opponents_active(&s);
            let [a, b] = benched(&s)[..] else { panic!() };
            let mut s = attached_to_benched(&s, MIST, a);
            assert_eq!(
                hex_hurl(&mut s, Some(&[a, b])),
                [damage(target, 90), counters(b, 1)]
            );
            assert_eq!(s.state().players[1].bench[0].counters, 0);
            assert_checks(&s);
        }

        #[test]
        fn a_prevention_of_damage_by_attacks_does_not_stop_them() {
            let s = ready(&[MAKUHITA, MAKUHITA], &[GUARD_TOOL]);
            let target = opponents_active(&s);
            let [a, _] = benched(&s)[..] else { panic!() };
            let mut s = attached_to_benched(&s, GUARD_TOOL, a);
            assert_eq!(
                hex_hurl(&mut s, Some(&[a, a])),
                [damage(target, 90), counters(a, 2)]
            );
            assert_checks(&s);
        }

        #[test]
        fn counters_that_bring_a_benched_pokemon_to_its_hp_knock_it_out_after_the_attack() {
            // Budew (30 HP) on their Bench with 10 damage: 2 counters Knock It Out.
            let s = ready(&[BUDEW], &[]);
            let [budew] = benched(&s)[..] else { panic!() };
            let mut s = with_damage(&s, budew, 10);
            let at = s.record().nodes.len();
            hex_hurl(&mut s, None);
            assert_eq!(
                s.record().nodes[at + 1].action.kind,
                ActionKind::KnockOut { pokemon: budew }
            );
            assert_eq!(
                s.record().nodes[at + 2].action.kind,
                ActionKind::TakePrizes { player: 0, count: 1 }
            );
            assert_checks(&s);
        }
    }
}
