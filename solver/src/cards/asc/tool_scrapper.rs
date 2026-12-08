// Tool Scrapper (ASC-212): "Choose up to 2 Pokémon Tools attached to Pokémon (yours or your
// opponent's) and discard them." Each Tool goes to its owner's discard pile. "Up to" in a
// Trainer takes at least 1 (owner 2026-12-07; TPCi Rules Team 2026-02-19,
// https://compendium.pokegym.net/ruling/2301/). With no Tool in
// play it would do nothing, so it can't be played (owner ruling, `docs/engine.md`, "Playing a
// card whose effect would do nothing").

card! {
    name: "Tool Scrapper",
    print: "ASC-212",
    review: Draft,
    item: discard_tools_in_play(up_to(2)),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const TOOL_SCRAPPER: &str = "ASC-212";
    const AIR_BALLOON: &str = "ASC-181";
    const BRAVE_BANGLE: &str = "WHT-80";
    const MAKUHITA: &str = "MEG-72";

    /// Attaches the card of a print in a player's hand to that player's Active, written by hand.
    fn attach_to_active(s: &Session, player: usize, print: &str) -> (Session<'static>, Id) {
        let me = &s.state().players[player];
        let card = me
            .hand
            .iter()
            .copied()
            .find(|&id| s.state().print_of(id) == Some(print))
            .unwrap();
        let on = me.active.as_ref().unwrap().stack[0];
        let s = with_changes(
            s,
            vec![ChangeKind::Move {
                cards: vec![card],
                to: Loc {
                    zone: Zone::Attached { on },
                    player: None,
                },
            }],
        );
        (s, card)
    }

    fn scrapper(s: &Session) -> Option<Result<(), Reason>> {
        let card = in_hand(s, TOOL_SCRAPPER)[0];
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, v)| v)
    }

    #[test]
    fn with_no_tool_in_play_it_cannot_be_played() {
        let s = facing(&[MAKUHITA, TOOL_SCRAPPER, AIR_BALLOON], 0, &[MAKUHITA], 0);
        assert_eq!(scrapper(&s), Some(Err(Reason::WouldHaveNoEffect)));
    }

    #[test]
    fn it_discards_up_to_2_tools_from_both_sides_each_to_its_owners_discard_pile() {
        let s = facing(
            &[MAKUHITA, TOOL_SCRAPPER, AIR_BALLOON],
            0,
            &[MAKUHITA, BRAVE_BANGLE],
            0,
        );
        let (s, yours) = attach_to_active(&s, 0, AIR_BALLOON);
        let (mut s, theirs) = attach_to_active(&s, 1, BRAVE_BANGLE);
        let card = in_hand(&s, TOOL_SCRAPPER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::Discard,
                options: vec![Pick::Card(yours), Pick::Card(theirs)],
                min: 1,
                max: 2,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(yours), Pick::Card(theirs)]).unwrap();
        assert_eq!(s.state().players[0].discard, vec![yours, card]);
        assert_eq!(s.state().players[1].discard, vec![theirs]);
        assert!(s.state().players[0].active.as_ref().unwrap().attached.is_empty());
        assert!(s.state().players[1].active.as_ref().unwrap().attached.is_empty());
        assert_checks(&s);
    }

    #[test]
    fn it_must_discard_at_least_one() {
        let s = facing(
            &[MAKUHITA, TOOL_SCRAPPER, AIR_BALLOON],
            0,
            &[MAKUHITA, BRAVE_BANGLE],
            0,
        );
        let (s, _) = attach_to_active(&s, 0, AIR_BALLOON);
        let (mut s, theirs) = attach_to_active(&s, 1, BRAVE_BANGLE);
        let card = in_hand(&s, TOOL_SCRAPPER)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        assert_eq!(s.answer(&[]), Err(Reason::TooFew));
        s.answer(&[Pick::Card(theirs)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.state().players[1].discard, vec![theirs]);
        assert_checks(&s);
    }
}
