// Genesect (SFA-40), Ability ACE Nullifier: "If this Pokémon has a Pokémon Tool attached, your
// opponent can't play any ACE SPEC cards from their hand." A restriction on the opponent, from
// wherever Genesect is in play, while its Ability isn't removed (`docs/engine.md`,
// "Restrictions"). Its attack, Magnetic Blast, has no text.

card! {
    name: "Genesect",
    print: "SFA-40",
    review: Draft,
    continuous: cant_play_ace_spec()
        .to(your_opponent())
        .while_holder(has_a_tool_attached()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Pick, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ChangeKind, Loc, Zone};

    const GENESECT: &str = "SFA-40";
    const SECRET_BOX: &str = "TWM-163"; // ACE SPEC Item
    const TOOL_SCRAPPER: &str = "ASC-212";
    const AIR_BALLOON: &str = "ASC-181";
    const FLUTTER_MANE: &str = "PRE-43";
    const MAKUHITA: &str = "MEG-72";

    /// The board with the opponent's Air Balloon (in their hand) attached to their Genesect
    /// (by its bottom card), a stand-in for their playing it.
    fn with_their_tool_on(s: &Session, genesect: Id) -> Session<'static> {
        let balloon = s.state().players[1]
            .hand
            .iter()
            .copied()
            .find(|&id| s.state().print_of(id) == Some(AIR_BALLOON))
            .expect("an Air Balloon in their hand");
        with_changes(
            s,
            vec![ChangeKind::Move {
                cards: vec![balloon],
                to: Loc {
                    zone: Zone::Attached { on: genesect },
                    player: None,
                },
            }],
        )
    }

    fn secret_box(s: &Session) -> Option<Result<(), Reason>> {
        let card = in_hand(s, SECRET_BOX)[0];
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::PlayCard { card })
            .map(|(_, v)| v)
    }

    #[test]
    fn with_a_tool_your_ace_spec_is_illegal_until_tool_scrapper_discards_the_tool() {
        let s = facing(
            &[MAKUHITA, SECRET_BOX, TOOL_SCRAPPER],
            0,
            &[GENESECT, AIR_BALLOON],
            0,
        );
        let genesect = opponents_active(&s);
        let mut s = with_their_tool_on(&s, genesect);
        assert_eq!(secret_box(&s), Some(Err(Reason::AceSpecRestricted)));
        let card = in_hand(&s, SECRET_BOX)[0];
        assert_eq!(
            s.clone().submit(Command::PlayCard { card }),
            Err(Reason::AceSpecRestricted)
        );

        let balloon = s.state().players[1].active.as_ref().unwrap().attached[0];
        let scrapper = in_hand(&s, TOOL_SCRAPPER)[0];
        s.submit(Command::PlayCard { card: scrapper }).unwrap();
        s.answer(&[Pick::Card(balloon)]).unwrap();
        assert_eq!(s.state().players[1].discard, vec![balloon]);
        assert_eq!(secret_box(&s), Some(Ok(())));
        assert_checks(&s);
    }

    #[test]
    fn with_no_tool_your_ace_spec_is_legal() {
        let s = facing(&[MAKUHITA, SECRET_BOX], 0, &[GENESECT], 0);
        assert_eq!(secret_box(&s), Some(Ok(())));
    }

    #[test]
    fn from_their_bench_with_a_tool_too() {
        let s = facing(&[MAKUHITA, SECRET_BOX], 0, &[MAKUHITA, GENESECT, AIR_BALLOON], 1);
        let genesect = s.state().players[1].bench[0].stack[0];
        let s = with_their_tool_on(&s, genesect);
        assert_eq!(secret_box(&s), Some(Err(Reason::AceSpecRestricted)));
    }

    #[test]
    fn your_active_flutter_mane_removes_ace_nullifier_from_their_active_genesect() {
        let s = facing(&[FLUTTER_MANE, SECRET_BOX], 0, &[GENESECT, AIR_BALLOON], 0);
        let genesect = opponents_active(&s);
        let s = with_their_tool_on(&s, genesect);
        assert_eq!(secret_box(&s), Some(Ok(())));
    }

    #[test]
    fn it_never_restricts_its_own_player() {
        let s = facing(&[GENESECT, SECRET_BOX, AIR_BALLOON], 0, &[MAKUHITA], 0);
        let genesect = s.state().players[0].active.as_ref().unwrap().stack[0];
        let balloon = in_hand(&s, AIR_BALLOON)[0];
        let s = with_changes(
            &s,
            vec![ChangeKind::Move {
                cards: vec![balloon],
                to: Loc {
                    zone: Zone::Attached { on: genesect },
                    player: None,
                },
            }],
        );
        assert_eq!(secret_box(&s), Some(Ok(())));
    }
}
