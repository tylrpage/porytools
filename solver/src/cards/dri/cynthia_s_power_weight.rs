// Cynthia's Power Weight (DRI-162): "The Cynthia's Pokémon this card is attached to gets +70
// HP." An HP modifier on the holder while its top card is a Cynthia's Pokémon: Knock Outs read
// HP after it, after an action and at Checkup (`docs/engine.md`, "Knock Outs, prizes and
// attacks (M8)").

card! {
    name: "Cynthia's Power Weight",
    print: "DRI-162",
    review: Draft,
    tool: hp(70).when_holder(pokemon().of_trainer("Cynthia's")),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::cards::{Review, Status, status};
    use crate::engine::continuous::hp;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::ActionKind;

    const POWER_WEIGHT: &str = "DRI-162";
    const TOOL_SCRAPPER: &str = "ASC-212";
    const GIBLE: &str = "ASC-109"; // Cynthia's Gible, Basic, 70 HP
    const MAKUHITA: &str = "MEG-72"; // Basic, 80 HP
    const FIGHTING: &str = "MEE-14";

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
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
    fn cynthias_gible_gets_70_more_hp_with_it() {
        let mut s = facing(&[GIBLE, POWER_WEIGHT], 0, &[MAKUHITA], 0);
        let gible = active(&s);
        assert_eq!(hp(&s, gible), Some(70));
        play(&mut s, POWER_WEIGHT, gible);
        assert_eq!(hp(&s, gible), Some(140));
        assert_checks(&s);
    }

    #[test]
    fn a_pokemon_that_is_not_cynthias_reads_its_printed_hp_with_it() {
        let mut s = facing(&[MAKUHITA, POWER_WEIGHT], 0, &[MAKUHITA], 0);
        let makuhita = active(&s);
        play(&mut s, POWER_WEIGHT, makuhita);
        assert_eq!(hp(&s, makuhita), Some(80));
        assert_checks(&s);
    }

    #[test]
    fn with_it_gible_holds_100_damage_and_is_knocked_out_once_it_is_discarded() {
        let mut s = facing(
            &[GIBLE, MAKUHITA, POWER_WEIGHT, TOOL_SCRAPPER, FIGHTING],
            1,
            &[MAKUHITA],
            0,
        );
        let gible = active(&s);
        play(&mut s, POWER_WEIGHT, gible);
        let mut s = with_damage(&s, gible, 100);
        // A complete action: the Knock Out check reads 140 HP.
        let card = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy { card, onto: gible }).unwrap();
        assert!(!knocked_out(&s));
        assert_eq!(active(&s), gible);
        let weight = attached_weight(&s);
        play(&mut s, TOOL_SCRAPPER, weight);
        assert!(knocked_out(&s));
        assert!(s.state().players[0].discard.contains(&gible));
        assert_eq!(s.state().players[1].prizes.len(), 5);
        assert_checks(&s);
    }

    fn attached_weight(s: &Session) -> Id {
        let active = s.state().players[0].active.as_ref().unwrap();
        *active
            .attached
            .iter()
            .find(|&&id| s.state().print_of(id) == Some(POWER_WEIGHT))
            .unwrap()
    }

    #[test]
    fn it_is_supported() {
        let card = cards().of_print(POWER_WEIGHT).unwrap();
        assert_eq!(status(card), Status::Supported(Review::Draft));
    }
}
