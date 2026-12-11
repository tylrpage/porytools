// Pecharunt ex (SFA-39), Ability Subjugating Chains: "Once during your turn, you may switch 1
// of your Benched Darkness Pokémon, except any Pecharunt ex, with your Active Pokémon. If you
// do, the new Active Pokémon is now Poisoned. You can't use more than 1 Subjugating Chains
// Ability each turn."
// Irritated Outburst {D}{D}, damage "60×": "This attack does 60 damage for each Prize card
// your opponent has taken."
// With no Benched Darkness Pokémon other than Pecharunt ex the switch would do nothing, and so
// would the poisoning that follows only "If you do": the Ability can't be used (the card rule).

card! {
    name: "Pecharunt ex",
    print: "SFA-39",
    review: Draft,
    ability: once_per_turn(
        switch_active()
            .of(pokemon().of_type(Darkness).except_named("Pecharunt ex"))
            .then(when(you_switched(), your_active_is_now(Poisoned))),
    )
    .only_one_per_turn_named("Subjugating Chains"),
    attack "Irritated Outburst": damage_for_each(60, prize_cards_your_opponent_took()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, ConditionKind};

    const PECHARUNT: &str = "SFA-39";
    const PECHARUNT_2: &str = "SFA-85"; // the same card, another print
    const PAWNIARD: &str = "PR-SV-111"; // a Basic Darkness Pokémon
    const MAKUHITA: &str = "MEG-72"; // Fighting, 80 HP, Weakness Psychic
    const ABRA: &str = "MEG-54"; // Psychic, 50 HP, Weakness Darkness
    const DARKNESS: &str = "MEE-7";

    fn verdict(s: &Session, pokemon: Id) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::UseAbility { pokemon })
            .map(|(_, verdict)| verdict)
    }

    fn benched(s: &Session, i: usize) -> Id {
        s.state().players[0].bench[i].stack[0]
    }

    #[test]
    fn it_switches_in_the_benched_darkness_pokemon_and_poisons_it() {
        // Makuhita Active; Benched: Pecharunt ex, Pawniard, another Pecharunt ex.
        let mut s = facing(&[MAKUHITA, PECHARUNT, PAWNIARD, PECHARUNT_2], 3, &[MAKUHITA], 0);
        let (pecharunt, pawniard) = (benched(&s, 0), benched(&s, 1));
        assert_eq!(verdict(&s, pecharunt), Some(Ok(())));
        s.submit(Command::UseAbility { pokemon: pecharunt }).unwrap();
        // Pawniard is the only option (not Makuhita, not a Pecharunt ex): no choice.
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            last_changes(&s),
            [
                ChangeKind::Switch {
                    player: 0,
                    bench: pawniard
                },
                ChangeKind::Condition {
                    pokemon: pawniard,
                    add: Some(ConditionKind::Poisoned),
                    remove: None
                },
            ]
        );
        let active = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(active.stack[0], pawniard);
        assert!(active.conditions.poisoned);
        assert_checks(&s);
    }

    #[test]
    fn the_options_are_only_the_benched_darkness_pokemon_except_pecharunt_ex() {
        let mut s = facing(
            &[MAKUHITA, PECHARUNT, PAWNIARD, MAKUHITA, PAWNIARD, PECHARUNT_2],
            5,
            &[MAKUHITA],
            0,
        );
        let pecharunt = benched(&s, 0);
        s.submit(Command::UseAbility { pokemon: pecharunt }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Benched,
                options: vec![Pick::Card(benched(&s, 1)), Pick::Card(benched(&s, 3))],
                min: 1,
                max: 1,
                only: vec![],
            })
        );
        let chosen = benched(&s, 3);
        s.answer(&[Pick::Card(chosen)]).unwrap();
        let active = s.state().players[0].active.as_ref().unwrap();
        assert_eq!(active.stack[0], chosen);
        assert!(active.conditions.poisoned);
        assert_checks(&s);
    }

    #[test]
    fn with_no_benched_darkness_pokemon_but_pecharunt_ex_it_cannot_be_used() {
        let mut s = facing(&[MAKUHITA, PECHARUNT, MAKUHITA, PECHARUNT_2], 3, &[MAKUHITA], 0);
        let pecharunt = benched(&s, 0);
        assert_eq!(verdict(&s, pecharunt), Some(Err(Reason::WouldHaveNoEffect)));
        assert_eq!(
            s.submit(Command::UseAbility { pokemon: pecharunt }),
            Err(Reason::WouldHaveNoEffect)
        );
    }

    #[test]
    fn only_one_subjugating_chains_a_turn() {
        let mut s = facing(
            &[MAKUHITA, PECHARUNT, PAWNIARD, PECHARUNT_2, PAWNIARD],
            4,
            &[MAKUHITA],
            0,
        );
        let (first, second) = (benched(&s, 0), benched(&s, 2));
        s.submit(Command::UseAbility { pokemon: first }).unwrap();
        s.answer(&[Pick::Card(benched(&s, 1))]).unwrap();
        assert_eq!(verdict(&s, second), Some(Err(Reason::NamedAbilityUsed)));
    }

    /// Going second, Pecharunt ex Active with {D}{D} against `defender`, after your opponent
    /// took `taken` Prize cards: Irritated Outburst's changes, and the Defending Pokémon.
    fn irritated_outburst(defender: &str, taken: u32) -> (Session<'static>, Id, Vec<ChangeKind>) {
        let s = facing_going_second(&[PECHARUNT, DARKNESS, DARKNESS], 0, &[defender], 0);
        let s = with_on_active(&s, 0, &[DARKNESS, DARKNESS]);
        let mut s = if taken > 0 {
            after_the_opponent_takes_prizes(s, taken)
        } else {
            s
        };
        let target = opponents_active(&s);
        let changes = attack(&mut s, 0);
        (s, target, changes)
    }

    #[test]
    fn irritated_outburst_does_60_for_each_prize_card_your_opponent_took() {
        let (s, target, changes) = irritated_outburst(MAKUHITA, 1);
        assert_eq!(
            changes,
            [ChangeKind::Damage {
                pokemon: target,
                amount: 60
            }]
        );
        assert_checks(&s);
        let (_, target, changes) = irritated_outburst(MAKUHITA, 3);
        assert_eq!(
            changes,
            [ChangeKind::Damage {
                pokemon: target,
                amount: 180
            }]
        );
    }

    #[test]
    fn with_no_prize_cards_taken_it_does_no_damage() {
        let (s, _, changes) = irritated_outburst(MAKUHITA, 0);
        assert_eq!(changes, []);
        assert_checks(&s);
    }

    #[test]
    fn weakness_doubles_the_worked_out_damage() {
        // 2 taken: 120, ×2 for Abra's Darkness Weakness.
        let (_, target, changes) = irritated_outburst(ABRA, 2);
        assert_eq!(
            changes,
            [ChangeKind::Damage {
                pokemon: target,
                amount: 240
            }]
        );
    }
}
