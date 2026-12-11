// Ancient Booster Energy Capsule (TEF-140): "The Ancient Pokémon this card is attached to gets
// +60 HP, recovers from all Special Conditions, and can't be affected by any Special
// Conditions." Two continuous effects on the holder while its top card is an Ancient Pokémon:
// an HP modifier (Knock Outs read HP after it, after an action and at Checkup) and the
// Special Conditions restriction Festival Grounds uses (it recovers in the action that makes
// the Capsule apply: the Capsule attached; `docs/engine.md`, "Knock Outs, prizes and attacks
// (M8)", "Restrictions").

card! {
    name: "Ancient Booster Energy Capsule",
    print: "TEF-140",
    review: Draft,
    tool: vec![
        hp(60).when_holder(pokemon().ancient()),
        no_special_conditions().when_holder(pokemon().ancient()),
    ],
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::cards::{Review, Status, status};
    use crate::engine::continuous::hp;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, ConditionKind};
    use crate::game::state::Conditions;

    const CAPSULE: &str = "TEF-140";
    const TOOL_SCRAPPER: &str = "ASC-212";
    const GREAT_TUSK: &str = "PRE-55"; // Ancient, Basic, 140 HP
    const MAKUHITA: &str = "MEG-72"; // Basic, 80 HP
    const FIGHTING: &str = "MEE-14";

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn conditions(s: &Session) -> Conditions {
        s.state().players[0].active.as_ref().unwrap().conditions
    }

    fn knocked_out(s: &Session) -> bool {
        s.record()
            .nodes
            .iter()
            .any(|n| matches!(n.action.kind, ActionKind::KnockOut { .. }))
    }

    /// Plays the print from your hand, picking `pick` if it asks which.
    fn play(s: &mut Session, print: &str, pick: Id) {
        let card = in_hand(s, print)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(c) = s.pause()
            && c.options.contains(&Pick::Card(pick))
        {
            s.answer(&[Pick::Card(pick)]).unwrap();
        }
    }

    #[test]
    fn ancient_pokemon_are_the_pokemon_cards_with_the_ancient_tag() {
        use crate::cards::dsl::pokemon;
        let cards = cards();
        let ancient = pokemon().ancient();
        assert!(ancient.passes(cards.of_print(GREAT_TUSK).unwrap()));
        assert!(!ancient.passes(cards.of_print(MAKUHITA).unwrap()));
        // The Capsule is an Ancient card, not an Ancient Pokémon.
        assert!(!ancient.passes(cards.of_print(CAPSULE).unwrap()));
    }

    #[test]
    fn great_tusk_gets_60_more_hp_and_recovers_from_its_special_conditions() {
        let s = facing(&[GREAT_TUSK, CAPSULE], 0, &[MAKUHITA], 0);
        let tusk = active(&s);
        let mut s = with_conditions(&s, tusk, &[ConditionKind::Confused, ConditionKind::Poisoned]);
        assert_eq!(hp(&s, tusk), Some(140));
        play(&mut s, CAPSULE, tusk);
        assert_eq!(hp(&s, tusk), Some(200));
        assert_eq!(conditions(&s), Conditions::default());
        // The recovery is part of the Capsule's action.
        assert!(last_changes(&s).contains(&ChangeKind::Condition {
            pokemon: tusk,
            add: None,
            remove: Some(ConditionKind::Poisoned),
        }));
        assert!(crate::engine::continuous::protected_from_conditions(&s, tusk));
        assert_checks(&s);
    }

    #[test]
    fn a_pokemon_that_is_not_ancient_reads_its_printed_hp_and_keeps_its_special_conditions() {
        let s = facing(&[MAKUHITA, CAPSULE], 0, &[MAKUHITA], 0);
        let makuhita = active(&s);
        let mut s = with_conditions(&s, makuhita, &[ConditionKind::Poisoned]);
        play(&mut s, CAPSULE, makuhita);
        assert_eq!(hp(&s, makuhita), Some(80));
        assert!(conditions(&s).poisoned);
        assert!(!crate::engine::continuous::protected_from_conditions(
            &s, makuhita
        ));
        assert_checks(&s);
    }

    #[test]
    fn with_it_great_tusk_holds_160_damage_and_is_knocked_out_once_it_is_discarded() {
        let mut s = facing(
            &[GREAT_TUSK, MAKUHITA, CAPSULE, TOOL_SCRAPPER, FIGHTING],
            1,
            &[MAKUHITA],
            0,
        );
        let tusk = active(&s);
        play(&mut s, CAPSULE, tusk);
        let mut s = with_damage(&s, tusk, 160);
        // A complete action: the Knock Out check reads 200 HP.
        let card = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy { card, onto: tusk }).unwrap();
        assert!(!knocked_out(&s));
        assert_eq!(active(&s), tusk);
        let capsule = attached_capsule(&s);
        play(&mut s, TOOL_SCRAPPER, capsule);
        assert!(knocked_out(&s));
        assert!(s.state().players[0].discard.contains(&tusk));
        assert_eq!(s.state().players[1].prizes.len(), 5);
        assert_checks(&s);
    }

    fn attached_capsule(s: &Session) -> Id {
        let active = s.state().players[0].active.as_ref().unwrap();
        *active
            .attached
            .iter()
            .find(|&&id| s.state().print_of(id) == Some(CAPSULE))
            .unwrap()
    }

    #[test]
    fn it_is_supported() {
        let card = cards().of_print(CAPSULE).unwrap();
        assert_eq!(status(card), Status::Supported(Review::Draft));
    }
}
