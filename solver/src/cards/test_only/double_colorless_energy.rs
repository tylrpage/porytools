// Double Colorless Test Energy (TEST-20), test-only: "As long as this card is attached to a
// Pokémon, it provides {C}{C} Energy." No real Standard card provides two units yet; this one
// tests that a Retreat Cost is paid by units and the `RetreatCost` choice offers only
// minimal sets (`docs/engine.md`, "Provides").

card! {
    name: "Double Colorless Test Energy",
    print: "TEST-20",
    review: Draft,
    energy: provides(Colorless).and(Colorless),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{ChoiceKind, Command, Pause, Pick, Reason};
    use crate::game::action::{ChangeKind, Loc, Zone};

    const RIOLU: &str = "SCR-81"; // Retreat Cost 1, Punch {F}{C}
    const MAKUHITA: &str = "MEG-72"; // Retreat Cost 2
    const FIGHTING: &str = "MEE-14";

    fn discard() -> Loc {
        Loc {
            zone: Zone::Discard,
            player: None,
        }
    }

    fn attached(s: &crate::engine::Session) -> Vec<crate::game::Id> {
        s.state().players[0].active.as_ref().unwrap().attached.clone()
    }

    fn benched(s: &crate::engine::Session) -> crate::game::Id {
        s.state().players[0].bench[0].stack[0]
    }

    #[test]
    fn retreat_cost_1_offers_either_card_alone_never_both() {
        let mut s = with_attached(RIOLU, &[MAKUHITA], &[DOUBLE_COLORLESS_ENERGY, FIGHTING]);
        let [dce, fighting] = attached(&s)[..] else {
            panic!()
        };
        let to = benched(&s);
        s.submit(Command::Retreat { to }).unwrap();
        let Pause::Choice(choice) = s.pause().clone() else {
            panic!("{:?}", s.pause())
        };
        assert_eq!(choice.kind, ChoiceKind::RetreatCost);
        assert_eq!(choice.options, vec![Pick::Card(dce), Pick::Card(fighting)]);
        assert_eq!((choice.min, choice.max), (1, 1));
        assert_eq!(
            choice.only,
            vec![vec![Pick::Card(dce)], vec![Pick::Card(fighting)]]
        );
        let mut both = s.clone();
        assert_eq!(
            both.answer(&[Pick::Card(dce), Pick::Card(fighting)]),
            Err(Reason::TooMany)
        );
        for pick in [dce, fighting] {
            let mut s = s.clone();
            s.answer(&[Pick::Card(pick)]).unwrap();
            let changes = last_changes(&s);
            assert_eq!(
                changes[0],
                ChangeKind::Move {
                    cards: vec![pick],
                    to: discard()
                }
            );
            assert_eq!(changes[1], ChangeKind::Switch { player: 0, bench: to });
            assert_checks(&s);
        }
    }

    #[test]
    fn retreat_cost_2_takes_only_the_2_unit_card_with_no_choice() {
        // The Basic alone doesn't cover it, and both together aren't minimal.
        for energy in [
            [DOUBLE_COLORLESS_ENERGY, FIGHTING],
            [FIGHTING, DOUBLE_COLORLESS_ENERGY],
        ] {
            let mut s = with_attached(MAKUHITA, &[RIOLU], &energy);
            let dce = attached(&s)
                .into_iter()
                .find(|&id| s.state().print_of(id) == Some(DOUBLE_COLORLESS_ENERGY))
                .unwrap();
            let to = benched(&s);
            s.submit(Command::Retreat { to }).unwrap();
            assert_eq!(s.pause(), &Pause::Commands(0));
            assert_eq!(
                last_changes(&s),
                vec![
                    ChangeKind::Move {
                        cards: vec![dce],
                        to: discard()
                    },
                    ChangeKind::Switch { player: 0, bench: to },
                ]
            );
            assert_checks(&s);
        }
    }

    #[test]
    fn it_pays_two_colorless_symbols_but_no_typed_one() {
        // Punch {F}{C}: two units, but neither is Fighting.
        let s = with_attached(RIOLU, &[], &[DOUBLE_COLORLESS_ENERGY]);
        let verdict = s
            .legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Attack { attack: 0 })
            .map(|(_, v)| v);
        assert_eq!(verdict, Some(Err(Reason::AttackCostNotMet)));
        // With a Basic Fighting Energy too, the Fighting pays {F} and the card {C}.
        let mut s = with_attached(RIOLU, &[], &[DOUBLE_COLORLESS_ENERGY, FIGHTING]);
        attack(&mut s, 0);
        assert_checks(&s);
    }
}
