// Punk Helmet (PFL-92): "If the Darkness Pokémon this card is attached to is in the Active Spot
// and is damaged by an attack from your opponent's Pokémon (even if this Pokémon is Knocked
// Out), place 4 damage counters on the Attacking Pokémon."
// The counters are a trigger after the attack, before the check ladder (`docs/engine.md`,
// "Knock Outs, prizes and attacks"): one `trigger` action of the Tool.
// Order (compendium): the attack's own effects finish first, then this trigger (2091,
// 2024-12-19, Aqua Return before Handheld Fan; 588, 2017-06-08, Sky Return before Shell Trap's
// counters). "The Attacking Pokémon" wherever it is, as long as it is still in play (2371,
// 2026-06-04, Exciting Dance and Spiky Energy): an attacker its attack put in the hand or deck
// takes nothing.

card! {
    name: "Punk Helmet",
    print: "PFL-92",
    review: Draft,
    tool: [],
    when_damaged_by_an_attack: if_holder(
        pokemon().of_type(Darkness),
        damage_counters(4, on_attacking_pokemon()),
    ),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Command, Outcome, Pause, Session};
    use crate::game::action::{ActionKind, ChangeKind};

    const HELMET: &str = "PFL-92";
    const PAWNIARD: &str = "PR-SV-111"; // Darkness, 70 HP
    const MAKUHITA: &str = "MEG-72"; // Fighting, 80 HP
    const RIOLU: &str = "SCR-81"; // 70 HP, Punch {F}{C}: 30
    const FIGHTING: &str = "MEE-14";

    /// Going first: your `holder` Active with Punk Helmet and `damage` on it; their Riolu Active
    /// with {F}{F}. Ends your turn and has Riolu Punch; the actions written from the attack on.
    fn punched(holder: &str, damage: u32) -> (Session<'static>, Vec<ActionKind>) {
        let s = facing(&[holder, HELMET], 0, &[RIOLU, FIGHTING, FIGHTING], 0);
        let s = with_on_active(&s, 0, &[HELMET]);
        let s = with_on_active(&s, 1, &[FIGHTING, FIGHTING]);
        let mine = s.state().players[0].active.as_ref().unwrap().stack[0];
        let mut s = if damage > 0 {
            with_damage(&s, mine, damage)
        } else {
            s
        };
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(1));
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: 0 }).unwrap();
        assert_checks(&s);
        let actions = s.record().nodes[at..]
            .iter()
            .map(|n| n.action.kind.clone())
            .collect();
        (s, actions)
    }

    #[test]
    fn on_a_darkness_pokemon_damaged_by_their_attack_it_places_4_counters_on_the_attacker() {
        let (s, actions) = punched(PAWNIARD, 0);
        let ActionKind::Trigger { player: 0, card } = actions[1] else {
            panic!("{actions:?}");
        };
        assert_eq!(s.card(card).unwrap().id, HELMET);
        let riolu = s.state().players[1].active.as_ref().unwrap();
        assert_eq!(riolu.counters, 4);
        let node = &s
            .record()
            .nodes
            .iter()
            .find(|n| n.action.kind == actions[1])
            .unwrap();
        assert_eq!(
            node.action.changes[0].kind,
            ChangeKind::Counters {
                pokemon: riolu.stack[0],
                count: 4
            }
        );
    }

    #[test]
    fn it_fires_even_when_the_damage_knocks_the_holder_out() {
        // 40 + Punch's 30 = Pawniard's 70 HP.
        let (s, actions) = punched(PAWNIARD, 40);
        assert!(
            matches!(actions[1], ActionKind::Trigger { player: 0, .. }),
            "{actions:?}"
        );
        assert!(matches!(actions[2], ActionKind::KnockOut { .. }), "{actions:?}");
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 4);
    }

    #[test]
    fn on_a_pokemon_that_is_not_darkness_it_does_nothing() {
        let (s, actions) = punched(MAKUHITA, 0);
        assert!(
            !actions.iter().any(|a| matches!(a, ActionKind::Trigger { .. })),
            "{actions:?}"
        );
        assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 0);
    }
}
