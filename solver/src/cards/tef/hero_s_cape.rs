// Hero's Cape (TEF-152): "The Pokémon this card is attached to gets +100 HP."
// An HP modifier on the holder: Knock Outs read HP after it, after an action and at Checkup
// (`docs/engine.md`, "Knock Outs, prizes and attacks (M8)").

card! {
    name: "Hero's Cape",
    print: "TEF-152",
    review: Draft,
    tool: hp(100),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::cards::{Review, Status, status};
    use crate::engine::continuous::hp;
    use crate::engine::{Command, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::ActionKind;

    const CAPE: &str = "TEF-152";
    const TOOL_SCRAPPER: &str = "ASC-212";
    const MAKUHITA: &str = "MEG-72"; // Basic, 80 HP
    const FIGHTING: &str = "MEE-14";

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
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
    fn the_pokemon_it_is_attached_to_gets_100_more_hp_and_no_other() {
        let mut s = facing(&[MAKUHITA, MAKUHITA, CAPE], 1, &[MAKUHITA], 0);
        let (yours, benched, theirs) = (
            active(&s, 0),
            s.state().players[0].bench[0].stack[0],
            active(&s, 1),
        );
        assert_eq!(hp(&s, yours), Some(80));
        play(&mut s, CAPE, yours);
        assert_eq!(hp(&s, yours), Some(180));
        assert_eq!(hp(&s, benched), Some(80));
        assert_eq!(hp(&s, theirs), Some(80));
        assert_checks(&s);
    }

    #[test]
    fn with_it_makuhita_holds_150_damage_and_is_knocked_out_once_it_is_discarded() {
        let mut s = facing(
            &[MAKUHITA, MAKUHITA, CAPE, TOOL_SCRAPPER, FIGHTING],
            1,
            &[MAKUHITA],
            0,
        );
        let makuhita = active(&s, 0);
        play(&mut s, CAPE, makuhita);
        let mut s = with_damage(&s, makuhita, 150);
        // A complete action: the Knock Out check reads 180 HP.
        let card = in_hand(&s, FIGHTING)[0];
        s.submit(Command::AttachEnergy { card, onto: makuhita }).unwrap();
        assert!(!knocked_out(&s));
        assert_eq!(active(&s, 0), makuhita);
        let cape = in_play_tool(&s);
        play(&mut s, TOOL_SCRAPPER, cape);
        assert!(knocked_out(&s));
        assert!(s.state().players[0].discard.contains(&makuhita));
        assert_eq!(s.state().players[1].prizes.len(), 5);
        assert_checks(&s);
    }

    fn in_play_tool(s: &Session) -> Id {
        let active = s.state().players[0].active.as_ref().unwrap();
        *active
            .attached
            .iter()
            .find(|&&id| s.state().print_of(id) == Some(CAPE))
            .unwrap()
    }

    #[test]
    fn it_is_supported() {
        let card = cards().of_print(CAPE).unwrap();
        assert_eq!(status(card), Status::Supported(Review::Draft));
    }
}
