// Enriching Energy (SSP-191), ACE SPEC: "As long as this card is attached to a Pokémon, it
// provides Colorless Energy. When you attach this card from your hand to a Pokémon, draw 4
// cards."
// The draw is an attach trigger (`docs/engine.md`, "Attach trigger"): only the turn's
// attachment from the hand fires it, and the draw goes inside that `attachEnergy`.

card! {
    name: "Enriching Energy",
    print: "SSP-191",
    review: Draft,
    energy: provides(Colorless),
    when_attached_from_hand: draw(4),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Reason, Session};
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};
    use crate::game::record::Contents;

    const ENRICHING: &str = "SSP-191";
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MAKUHITA.into(), 8),
            (ENRICHING.into(), 1),
            (ANY_ENERGY_ATTACH_ITEM.into(), 1),
            (FIGHTING.into(), 50),
        ]
    }

    fn board(hand: &[&str], bench: usize) -> Session<'static> {
        your_turn_1(deck(), hand, bench, &[FIGHTING; 6], FIGHTING)
    }

    fn active(s: &Session) -> crate::game::Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    #[test]
    fn attached_from_the_hand_it_draws_4_inside_the_attach_energy_action() {
        let hand = [
            MAKUHITA, ENRICHING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = board(&hand, 0);
        let card = in_hand(&s, ENRICHING)[0];
        let onto = active(&s);
        let nodes = s.record().nodes.len();
        s.submit(Command::AttachEnergy { card, onto }).unwrap();

        // The draw is a chance inside the open action: no node is written yet.
        let Pause::Chance(Chance {
            kind: ChanceKind::Cards { player: 0, count: 4 },
            ..
        }) = s.pause()
        else {
            panic!("{:?}", s.pause());
        };
        assert_eq!(s.record().nodes.len(), nodes);
        s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA, FIGHTING, FIGHTING])))
            .unwrap();

        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(s.record().nodes.len(), nodes + 1);
        let action = &s.record().nodes.last().unwrap().action;
        assert_eq!(
            action.kind,
            ActionKind::AttachEnergy {
                player: 0,
                card,
                onto
            }
        );
        let changes = last_changes(&s);
        assert_eq!(
            changes[0],
            ChangeKind::Move {
                cards: vec![card],
                to: Loc {
                    zone: Zone::Attached { on: onto },
                    player: None
                }
            }
        );
        assert!(matches!(&changes[1], ChangeKind::Draw { player: 0, cards } if cards.len() == 4));
        assert_eq!(changes.len(), 2);
        // 7 − Active − Enriching + the draw for turn + 4.
        assert_eq!(s.state().players[0].hand.len(), 10);
        assert_checks(&s);
    }

    #[test]
    fn attached_by_an_effect_it_draws_nothing() {
        // Any Energy Attach Item: "Attach an Energy card from your discard pile to 1 of your
        // Benched Pokémon." Enriching Energy goes from the discard pile, not the hand.
        let hand = [
            MAKUHITA,
            MAKUHITA,
            ANY_ENERGY_ATTACH_ITEM,
            ENRICHING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ];
        let s = board(&hand, 1);
        let enriching = in_hand(&s, ENRICHING)[0];
        let mut s = with_in_discard(&s, &[enriching]);
        let item = in_hand(&s, ANY_ENERGY_ATTACH_ITEM)[0];
        let hand_before = s.state().players[0].hand.len();
        s.submit(Command::PlayCard { card: item }).unwrap();
        // The only Energy in the pile and the only Benched Pokémon: no choice.
        while let Pause::Choice(choice) = s.pause().clone() {
            s.answer(&[choice.options[0].clone()]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
        let benched = &s.state().players[0].bench[0];
        assert_eq!(benched.attached, vec![enriching]);
        assert!(
            !last_changes(&s)
                .iter()
                .any(|c| matches!(c, ChangeKind::Draw { .. }))
        );
        // Only the Item left the hand.
        assert_eq!(s.state().players[0].hand.len(), hand_before - 1);
        assert_checks(&s);
    }

    #[test]
    fn it_is_the_turns_attachment() {
        let hand = [
            MAKUHITA, ENRICHING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let mut s = board(&hand, 0);
        let card = in_hand(&s, ENRICHING)[0];
        let onto = active(&s);
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        s.roll().unwrap();
        let fighting = in_hand(&s, FIGHTING)[0];
        assert_eq!(
            s.submit(Command::AttachEnergy { card: fighting, onto }),
            Err(Reason::EnergyAlreadyAttached)
        );
        assert_checks(&s);
    }
}
