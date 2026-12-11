// Growing Grass Energy (POR-86): "As long as this card is attached to a Pokémon, it provides
// {G} Energy. The {G} Pokémon this card is attached to gets +20 HP." The +20 HP is a
// continuous effect on the holder while it's a Grass Pokémon: Knock Outs read HP after it, after
// an action and at Checkup (`docs/engine.md`, "Knock Outs, prizes and attacks (M8)").

card! {
    name: "Growing Grass Energy",
    print: "POR-86",
    review: Draft,
    energy: provides(Grass),
    continuous: hp(20).when_holder(pokemon().of_type(Grass)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Reason};

    const GROWING_GRASS: &str = "POR-86";
    const MIST: &str = "TEF-161";
    const TANGELA: &str = "TWM-1"; // 80 HP, Retreat Cost 2, Vine Slap {G}{C}
    const MAKUHITA: &str = "MEG-72";

    fn vine_slap(s: &crate::engine::Session) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack: 1 })
            .map(|(_, v)| v)
    }

    #[test]
    fn it_declares_20_more_hp_for_the_grass_pokemon_it_is_attached_to() {
        use crate::cards::dsl::{Grass, pokemon};
        use crate::engine::continuous::Source;
        use crate::engine::{Amount, ContinuousEffect, ContinuousKind, ModifierKind, Role, Target};
        assert_eq!(
            super::def().continuous,
            vec![ContinuousEffect {
                source: Source::Attached,
                target: Target {
                    role: Role::Holder,
                    filter: None,
                    is: None,
                },
                condition: Some(pokemon().of_type(Grass)),
                holder_is: None,
                when: None,
                kind: ContinuousKind::Modifier(ModifierKind::Hp(Amount::By(20))),
            }]
        );
    }

    #[test]
    fn it_pays_a_grass_symbol() {
        let mut s = with_attached(TANGELA, &[], &[GROWING_GRASS, MIST]);
        assert_eq!(vine_slap(&s), Some(Ok(())));
        attack(&mut s, 1);
        assert_checks(&s);
    }

    fn tangela(s: &crate::engine::Session) -> crate::game::Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn knocked_out(s: &crate::engine::Session) -> bool {
        s.record()
            .nodes
            .iter()
            .any(|n| matches!(n.action.kind, crate::game::action::ActionKind::KnockOut { .. }))
    }

    #[test]
    fn with_it_tangela_stays_in_play_with_damage_equal_to_its_printed_hp_until_it_is_gone() {
        // Tangela, 80 HP, +20 with Growing Grass: 80 damage leaves it in play.
        let s = with_attached(TANGELA, &[MAKUHITA], &[GROWING_GRASS, MIST]);
        let tangela = tangela(&s);
        let mut s = with_damage(&s, tangela, 80);
        assert!(!knocked_out(&s));
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack[0], tangela);
        // Retreating pays its {C}{C} with both Energy: back to 80 HP, Knocked Out once the
        // retreat is done.
        let makuhita = s.state().players[0].bench[0].stack[0];
        s.submit(Command::Retreat { to: makuhita }).unwrap();
        assert!(knocked_out(&s));
        assert!(s.state().players[0].discard.contains(&tangela));
        assert_eq!(s.state().players[1].prizes.len(), 5);
        assert_checks(&s);
    }

    #[test]
    fn at_checkup_the_knock_out_reads_its_hp_with_the_20_more() {
        use crate::game::action::ConditionKind;
        // 70 damage and Poisoned: 80 after the Checkup, below its 100 HP.
        let s = with_attached(TANGELA, &[MAKUHITA], &[GROWING_GRASS]);
        let tangela = tangela(&s);
        let s = with_damage(&s, tangela, 70);
        let mut s = with_conditions(&s, tangela, &[ConditionKind::Poisoned]);
        s.submit(Command::EndTurn).unwrap();
        assert!(!knocked_out(&s));
        assert_eq!(s.state().players[0].active.as_ref().unwrap().stack[0], tangela);
        assert_checks(&s);
    }

    #[test]
    fn without_it_the_grass_symbol_is_unpaid() {
        let s = with_attached(TANGELA, &[], &[MIST, MIST]);
        assert_eq!(vine_slap(&s), Some(Err(Reason::AttackCostNotMet)));
    }
}
