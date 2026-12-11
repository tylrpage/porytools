// Hariyama (MEG-73), Ability Heave-Ho Catcher: "Once during your turn, when you play this
// Pokémon from your hand to evolve 1 of your Pokémon, you may use this Ability. Switch in 1 of
// your opponent's Benched Pokémon to the Active Spot."
// Attack Wild Press {F}{F}{F}, 210: "This Pokémon also does 70 damage to itself."
// Self-damage comes after the damage to the opponent, with no Weakness, Resistance or effects
// on the Defending Pokémon; a prevention on Hariyama that covers its own attacks stops it
// (`docs/engine.md`, "Knock Outs, prizes and attacks (M8)").

card! {
    name: "Hariyama",
    print: "MEG-73",
    review: Draft,
    ability: once_per_turn(switch_in_opponents_benched())
        .when_played_from_hand_to_evolve()
        .may(),
    attack "Wild Press": self_damage(70),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Command, Outcome, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind};

    const HARIYAMA: &str = "MEG-73"; // 150 HP
    const MAKUHITA: &str = "MEG-72"; // 80 HP
    const RIOLU: &str = "MEG-76";
    const BUDEW: &str = "PRE-4"; // 30 HP
    const FIGHTING: &str = "MEE-14";

    const WILD_PRESS: u8 = 0;

    fn active(s: &Session, player: usize) -> Id {
        s.state().players[player].active.as_ref().unwrap().stack[0]
    }

    /// Against the passive opponent: Hariyama Active with {F}{F}{F} and `extra` attached.
    fn hariyama_ready(extra: &[&str]) -> Session<'static> {
        let mut hand = vec![HARIYAMA, FIGHTING, FIGHTING];
        hand.extend_from_slice(extra);
        let s = with_attached_and_hand(MAKUHITA, &[], &[FIGHTING], &hand);
        with_on_active(&s, 0, &hand)
    }

    fn damage(pokemon: Id, amount: u32) -> ChangeKind {
        ChangeKind::Damage { pokemon, amount }
    }

    #[test]
    fn wild_press_does_210_to_the_opponent_then_70_to_itself() {
        let mut s = hariyama_ready(&[]);
        let (hariyama, target) = (active(&s, 0), opponents_active(&s));
        assert_eq!(
            attack(&mut s, WILD_PRESS),
            [damage(target, 210), damage(hariyama, 70)]
        );
        assert_checks(&s);
    }

    #[test]
    fn a_prevention_of_all_damage_by_attacks_on_hariyama_stops_the_self_damage() {
        let mut s = hariyama_ready(&[GUARD_TOOL]);
        let target = opponents_active(&s);
        assert_eq!(attack(&mut s, WILD_PRESS), [damage(target, 210)]);
        assert_checks(&s);
    }

    #[test]
    fn a_prevention_of_damage_from_the_opponents_attacks_does_not_stop_it() {
        let mut s = hariyama_ready(&[SHIELD_TOOL]);
        let (hariyama, target) = (active(&s, 0), opponents_active(&s));
        assert_eq!(
            attack(&mut s, WILD_PRESS),
            [damage(target, 210), damage(hariyama, 70)]
        );
        assert_checks(&s);
    }

    #[test]
    fn when_wild_press_knocks_out_both_pokemon_each_player_takes_a_prize_and_promotes() {
        // Your Makuhita becomes Hariyama with {F}{F}{F} and 80 damage; Riolu on your
        // Bench. Their Makuhita Active, Budew on their Bench.
        let s = facing_going_second(
            &[MAKUHITA, RIOLU, HARIYAMA, FIGHTING, FIGHTING, FIGHTING],
            1,
            &[MAKUHITA, BUDEW],
            1,
        );
        let s = with_on_active(&s, 0, &[HARIYAMA, FIGHTING, FIGHTING, FIGHTING]);
        let mut s = with_damage(&s, active(&s, 0), 80);
        let (hariyama, theirs) = (active(&s, 0), active(&s, 1));
        let (riolu, budew) = (
            s.state().players[0].bench[0].stack[0],
            s.state().players[1].bench[0].stack[0],
        );
        let at = s.record().nodes.len();
        s.submit(Command::Attack { attack: WILD_PRESS }).unwrap();
        let kinds: Vec<ActionKind> = s.record().nodes[at..]
            .iter()
            .map(|n| n.action.kind.clone())
            .collect();
        assert!(matches!(kinds[0], ActionKind::Attack { .. }), "{kinds:?}");
        // Each player takes their Prize card (all their prizes are Makuhita: no chance to
        // call), yours first.
        let takers: Vec<u8> = kinds
            .iter()
            .filter_map(|k| match k {
                ActionKind::TakePrizes { player, count: 1 } => Some(*player),
                _ => None,
            })
            .collect();
        assert_eq!(takers, [0, 1], "{kinds:?}");
        let mut knocked_out: Vec<Id> = kinds
            .iter()
            .filter_map(|k| match k {
                ActionKind::KnockOut { pokemon } => Some(*pokemon),
                _ => None,
            })
            .collect();
        knocked_out.sort_unstable();
        let mut both = vec![hariyama, theirs];
        both.sort_unstable();
        assert_eq!(knocked_out, both, "{kinds:?}");
        for player in [0, 1] {
            assert_eq!(s.state().players[player].prizes.len(), 5);
        }
        assert_eq!(active(&s, 0), riolu);
        assert_eq!(active(&s, 1), budew);
        for gone in [hariyama, theirs] {
            assert!(
                s.state().players.iter().any(|p| p.discard.contains(&gone)),
                "{gone} in a discard pile"
            );
        }
        assert_checks(&s);
    }

    /// Going second against Makuhita Active with Budew on the Bench, at your turn 2's commands:
    /// Riolu Active, Makuhita on your Bench, Hariyama in hand.
    fn heave_ho_ready() -> Session<'static> {
        let mut s = facing_going_second(&[RIOLU, MAKUHITA, HARIYAMA], 1, &[MAKUHITA, BUDEW], 1);
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        s.submit(Command::EndTurn).unwrap();
        s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        s
    }

    #[test]
    fn evolving_on_the_bench_it_may_switch_in_the_opponents_benched_pokemon() {
        // The sample log: "Player evolved Makuhita to Hariyama on the Bench. / Player's
        // Hariyama used Heave-Ho Catcher. / - Opponent's Ceruledge ex was switched with
        // Opponent's Moltres to become the Active Pokémon."
        let mut s = heave_ho_ready();
        let makuhita = s.state().players[0].bench[0].stack[0];
        let (their_active, budew) = (active(&s, 1), s.state().players[1].bench[0].stack[0]);
        let card = in_hand(&s, HARIYAMA)[0];
        s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
        assert_eq!(
            s.pause(),
            &Pause::Choice(Choice {
                player: 0,
                kind: ChoiceKind::May,
                options: vec![Pick::Card(makuhita)],
                min: 0,
                max: 1,
                only: Vec::new(),
            })
        );
        s.answer(&[Pick::Card(makuhita)]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: makuhita
            }
        );
        assert_eq!(active(&s, 1), budew);
        assert_eq!(s.state().players[1].bench[0].stack[0], their_active);
        assert_checks(&s);
    }

    #[test]
    fn declined_the_opponents_active_stays() {
        let mut s = heave_ho_ready();
        let makuhita = s.state().players[0].bench[0].stack[0];
        let their_active = active(&s, 1);
        let card = in_hand(&s, HARIYAMA)[0];
        s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(active(&s, 1), their_active);
        assert_checks(&s);
    }

    #[test]
    fn with_no_opponents_benched_pokemon_it_is_not_offered() {
        // Against the passive opponent the switch would do nothing.
        let s = with_attached_and_hand(MAKUHITA, &[], &[FIGHTING], &[HARIYAMA]);
        let mut s = s;
        next_turn(&mut s, MAKUHITA);
        let makuhita = active(&s, 0);
        let card = in_hand(&s, HARIYAMA)[0];
        s.submit(Command::Evolve { card, onto: makuhita }).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert!(matches!(
            s.record().nodes.last().unwrap().action.kind,
            ActionKind::Evolve { .. }
        ));
        assert_checks(&s);
    }
}
