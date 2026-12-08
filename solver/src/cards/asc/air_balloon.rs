// Air Balloon (ASC-181): "The Retreat Cost of the Pokémon this card is attached to is {C}{C}
// less." A reduction never goes below 0 (`docs/engine.md`, "Cost modifiers").

card! {
    name: "Air Balloon",
    print: "ASC-181",
    review: Draft,
    tool: retreat_cost(less(&[Colorless, Colorless])),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Pause, Pick, Reason, Session};
    use crate::game::Id;

    const AIR_BALLOON: &str = "ASC-181";
    const RIOLU: &str = "SCR-81"; // Retreat Cost 1
    const PINECO: &str = "TEF-2"; // Retreat Cost 2
    const DHELMISE: &str = "TEF-19"; // Retreat Cost 3
    const MAKUHITA: &str = "MEG-72";
    const FIGHTING: &str = "MEE-14";

    /// Plays the Air Balloon in your hand onto your Pokémon `onto` (by its bottom card).
    fn balloon_onto(s: &mut Session, onto: Id) {
        let card = in_hand(s, AIR_BALLOON)[0];
        s.submit(Command::PlayCard { card }).unwrap();
        if let Pause::Choice(_) = s.pause() {
            s.answer(&[Pick::Card(onto)]).unwrap();
        }
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn benched(s: &Session) -> Id {
        s.state().players[0].bench[0].stack[0]
    }

    #[test]
    fn on_a_retreat_cost_2_pokemon_it_retreats_for_free_with_no_choice() {
        let mut s = with_attached_and_hand(PINECO, &[MAKUHITA], &[FIGHTING, FIGHTING], &[AIR_BALLOON]);
        let pineco = active(&s);
        balloon_onto(&mut s, pineco);
        let attached = s.state().players[0].active.as_ref().unwrap().attached.len();
        s.submit(Command::Retreat { to: benched(&s) }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(s.state().players[0].discard.is_empty());
        // Pineco is on the Bench with its 2 Energy and the Air Balloon still attached.
        let pk = &s.state().players[0].bench[0];
        assert_eq!(pk.stack[0], pineco);
        assert_eq!(pk.attached.len(), attached);
        assert_checks(&s);
    }

    #[test]
    fn on_a_retreat_cost_3_pokemon_it_leaves_one_unit_to_pay() {
        let mut s = with_attached_and_hand(DHELMISE, &[MAKUHITA], &[FIGHTING, FIGHTING], &[AIR_BALLOON]);
        let dhelmise = active(&s);
        balloon_onto(&mut s, dhelmise);
        let energy: Vec<Id> = s.state().players[0].active.as_ref().unwrap().attached[..2].to_vec();
        s.submit(Command::Retreat { to: benched(&s) }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::RetreatCost,
                options: energy.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(energy[1])]).unwrap();
        assert_eq!(s.state().players[0].discard, vec![energy[1]]);
        assert_checks(&s);
    }

    #[test]
    fn on_a_retreat_cost_1_pokemon_it_takes_the_cost_to_0_not_below() {
        let mut s = with_attached_and_hand(RIOLU, &[MAKUHITA], &[], &[AIR_BALLOON]);
        let riolu = active(&s);
        balloon_onto(&mut s, riolu);
        assert_eq!(crate::engine::continuous::retreat_cost(&s, 0), 0);
        s.submit(Command::Retreat { to: benched(&s) }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn on_a_benched_pokemon_it_leaves_the_actives_retreat_cost_alone() {
        let mut s = with_attached_and_hand(PINECO, &[MAKUHITA], &[FIGHTING], &[AIR_BALLOON]);
        let makuhita = benched(&s);
        balloon_onto(&mut s, makuhita);
        let to = benched(&s);
        let verdict = s
            .legal_commands()
            .into_iter()
            .find(|(c, _)| *c == Command::Retreat { to })
            .map(|(_, v)| v);
        assert_eq!(verdict, Some(Err(Reason::RetreatCostNotMet)));
        assert_eq!(s.submit(Command::Retreat { to }), Err(Reason::RetreatCostNotMet));
    }
}
