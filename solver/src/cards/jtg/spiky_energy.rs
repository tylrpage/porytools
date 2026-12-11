// Spiky Energy (JTG-159): "As long as this card is attached to a Pokémon, it provides Colorless
// Energy. If the Pokémon this card is attached to is in the Active Spot and is damaged by an
// attack from your opponent's Pokémon (even if this Pokémon is Knocked Out), put 2 damage
// counters on the Attacking Pokémon."
// The counters are a trigger after the attack, before the check ladder (`docs/engine.md`,
// "Knock Outs, prizes and attacks"): one `trigger` action of the Energy. They come from the
// Energy, not from an attack, so nothing that prevents attacks' effects stops them.
// Order (compendium): the attack's own effects finish first, then this trigger (2091,
// 2024-12-19, Aqua Return before Handheld Fan; 588, 2017-06-08, Sky Return before Shell Trap's
// counters). "The Attacking Pokémon" wherever it is, as long as it is still in play (2371,
// 2026-06-04, Exciting Dance and Spiky Energy): an attacker its attack put in the hand or deck
// takes nothing.

card! {
    name: "Spiky Energy",
    print: "JTG-159",
    review: Draft,
    energy: provides(Colorless),
    when_damaged_by_an_attack: damage_counters(2, on_attacking_pokemon()),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, Loc, Zone};

    const SPIKY: &str = "JTG-159";
    const MAKUHITA: &str = "MEG-72"; // 80 HP, the holder
    const RIOLU: &str = "SCR-81"; // 70 HP, Punch {F}{C}: 30
    const FIGHTING: &str = "MEE-14";

    /// Going first: your Makuhita Active with Spiky Energy attached (`spiky_on_bench`: on your
    /// Benched Makuhita instead) and `damage` on it, their `attacker` Active with {F}{F}.
    fn board(attacker: &str, damage: u32, spiky_on_bench: bool) -> Session<'static> {
        let s = facing(
            &[MAKUHITA, MAKUHITA, SPIKY, GUARD_TOOL],
            1,
            &[attacker, FIGHTING, FIGHTING],
            0,
        );
        let s = if spiky_on_bench {
            let me = &s.state().players[0];
            let card = in_hand(&s, SPIKY)[0];
            let on = me.bench[0].stack[0];
            with_changes(
                &s,
                vec![ChangeKind::Move {
                    cards: vec![card],
                    to: Loc {
                        zone: Zone::Attached { on },
                        player: None,
                    },
                }],
            )
        } else {
            with_on_active(&s, 0, &[SPIKY])
        };
        let s = with_on_active(&s, 1, &[FIGHTING, FIGHTING]);
        let mine = s.state().players[0].active.as_ref().unwrap().stack[0];
        if damage > 0 {
            with_damage(&s, mine, damage)
        } else {
            s
        }
    }

    /// Ends your turn and has the opponent use their Active's attack at `position`; the
    /// actions written from the attack on.
    fn their_attack(s: &mut Session, position: u8) -> Vec<ActionKind> {
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: position }).unwrap();
        assert_checks(s);
        s.record().nodes[at..]
            .iter()
            .map(|n| n.action.kind.clone())
            .collect()
    }

    fn changes_of(s: &Session, kind: ActionKind) -> Vec<ChangeKind> {
        let node = s
            .record()
            .nodes
            .iter()
            .find(|n| n.action.kind == kind)
            .expect("written");
        node.action.changes.iter().map(|c| c.kind.clone()).collect()
    }

    fn spiky(s: &Session) -> Id {
        let me = &s.state().players[0];
        me.active
            .iter()
            .chain(&me.bench)
            .flat_map(|pk| &pk.attached)
            .copied()
            .find(|&id| s.card(id).is_some_and(|c| c.id == SPIKY))
            .expect("attached")
    }

    #[test]
    fn damaged_by_their_attack_it_puts_2_damage_counters_on_the_attacking_pokemon() {
        let mut s = board(RIOLU, 0, false);
        let card = spiky(&s);
        let riolu = opponents_active(&s);
        let actions = their_attack(&mut s, 0);
        let trigger = ActionKind::Trigger { player: 0, card };
        assert_eq!(actions[1], trigger);
        assert_eq!(
            changes_of(&s, trigger),
            vec![ChangeKind::Counters {
                pokemon: riolu,
                count: 2
            }]
        );
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 2);
    }

    #[test]
    fn it_fires_even_when_the_damage_knocks_the_holder_out_before_the_knock_out() {
        // 50 + Punch's 30 = Makuhita's 80 HP.
        let mut s = board(RIOLU, 50, false);
        let card = spiky(&s);
        let makuhita = s.state().players[0].active.as_ref().unwrap().stack[0];
        let riolu = opponents_active(&s);
        let actions = their_attack(&mut s, 0);
        assert_eq!(actions[1], ActionKind::Trigger { player: 0, card });
        assert!(matches!(actions[2], ActionKind::KnockOut { .. }), "{actions:?}");
        assert!(s.state().players[0].discard.contains(&makuhita));
        assert!(s.state().players[0].discard.contains(&card));
        assert_eq!(s.state().players[1].active.as_ref().unwrap().stack[0], riolu);
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 2);
    }

    #[test]
    fn the_counters_can_knock_out_the_attacking_pokemon() {
        // Riolu, 70 HP, with 50 on it: the 2 counters Knock it Out after the attack.
        let s = board(RIOLU, 0, false);
        let riolu = opponents_active(&s);
        let mut s = with_damage(&s, riolu, 50);
        their_attack(&mut s, 0);
        assert!(s.state().players[1].discard.contains(&riolu));
    }

    #[test]
    fn an_attack_that_does_no_damage_fires_nothing() {
        // Glare: no damage, only its lockout.
        let mut s = board(CLINGING_POKEMON, 0, false);
        let actions = their_attack(&mut s, 1);
        assert!(
            !actions.iter().any(|a| matches!(a, ActionKind::Trigger { .. })),
            "{actions:?}"
        );
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
    }

    #[test]
    fn prevented_damage_fires_nothing() {
        let s = board(RIOLU, 0, false);
        let mut s = with_on_active(&s, 0, &[GUARD_TOOL]);
        let actions = their_attack(&mut s, 0);
        assert!(
            !actions.iter().any(|a| matches!(a, ActionKind::Trigger { .. })),
            "{actions:?}"
        );
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
    }

    #[test]
    fn on_a_benched_pokemon_it_fires_nothing_when_the_active_is_damaged() {
        let mut s = board(RIOLU, 0, true);
        let actions = their_attack(&mut s, 0);
        assert!(
            !actions.iter().any(|a| matches!(a, ActionKind::Trigger { .. })),
            "{actions:?}"
        );
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
    }

    #[test]
    fn a_knock_out_after_its_trigger_is_still_by_damage_from_the_attack() {
        // Lillie's Clefairy ex with Lillie's Pearl and 160 damage: Punch Knocks it Out, the
        // trigger resolves first, and the Pearl still takes 1 off the 2 Prize cards.
        const CLEFAIRY_EX: &str = "ASC-76";
        const PEARL: &str = "JTG-151";
        let s = facing(&[CLEFAIRY_EX, SPIKY, PEARL], 0, &[RIOLU, FIGHTING, FIGHTING], 0);
        let s = with_on_active(&s, 0, &[SPIKY, PEARL]);
        let s = with_on_active(&s, 1, &[FIGHTING, FIGHTING]);
        let clefairy = s.state().players[0].active.as_ref().unwrap().stack[0];
        let mut s = with_damage(&s, clefairy, 160);
        let actions = their_attack(&mut s, 0);
        assert!(
            matches!(actions[1], ActionKind::Trigger { player: 0, .. }),
            "{actions:?}"
        );
        assert!(
            actions.contains(&ActionKind::TakePrizes { player: 1, count: 1 }),
            "{actions:?}"
        );
    }
}
