// Seaking (PRE-21), Ability Festival Lead: "If Festival Grounds is in play, this Pokémon may
// use an attack it has twice. If the first attack Knocks Out your opponent's Active Pokémon,
// you may attack again after your opponent chooses a new Active Pokémon." A modifier on this
// Pokémon while Festival Grounds is in play: after its first attack and the check ladder, the
// turn goes on and it may attack again (`docs/engine.md`, "A second attack").
// Rapid Draw {C}, 60: "Draw 2 cards."

card! {
    name: "Seaking",
    print: "PRE-21",
    review: Draft,
    continuous: attack_twice().when(stadium_in_play("Festival Grounds")),
    attack "Rapid Draw": draw(2),
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Reason, Session};
    use crate::game::Id;
    use crate::game::action::{ActionKind, ChangeKind, ConditionKind};

    const SEAKING: &str = "PRE-21";
    const GOLDEEN: &str = "PRE-20";
    const FESTIVAL_GROUNDS: &str = "PRE-108";
    const WATER: &str = "MEE-3";
    const MAKUHITA: &str = "MEG-72"; // 80 HP, Weakness Psychic

    const RAPID_DRAW: u8 = 0;

    fn active(s: &Session) -> Id {
        s.state().players[0].active.as_ref().unwrap().stack[0]
    }

    fn verdict(s: &Session, command: Command) -> Option<Result<(), Reason>> {
        s.legal_commands()
            .into_iter()
            .find(|(c, _)| *c == command)
            .map(|(_, v)| v)
    }

    /// Going second, at your commands: Seaking (on Goldeen) Active with a {W} attached, Festival
    /// Grounds and a Makuhita in your hand, against Makuhita Active with `their_bench` Makuhita
    /// on the Bench.
    fn seaking_ready(their_bench: usize) -> Session<'static> {
        let s = facing_going_second(
            &[GOLDEEN, SEAKING, WATER, FESTIVAL_GROUNDS, MAKUHITA],
            0,
            &[MAKUHITA, MAKUHITA],
            their_bench,
        );
        with_on_active(&s, 0, &[SEAKING, WATER])
    }

    fn play_festival_grounds(s: &mut Session) {
        let card = in_hand(s, FESTIVAL_GROUNDS)[0];
        s.submit(Command::PlayCard { card }).unwrap();
    }

    /// Rapid Draw, its 2 cards drawn (Makuhita).
    fn rapid_draw(s: &mut Session) {
        s.submit(Command::Attack { attack: RAPID_DRAW }).unwrap();
        assert!(matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::Cards { player: 0, count: 2 },
                ..
            })
        ));
        s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
    }

    fn attacks(s: &Session) -> usize {
        s.record()
            .nodes
            .iter()
            .filter(|n| matches!(n.action.kind, ActionKind::Attack { player: 0, .. }))
            .count()
    }

    #[test]
    fn with_festival_grounds_in_play_rapid_draw_twice_draws_4() {
        let mut s = seaking_ready(0);
        play_festival_grounds(&mut s);
        let hand = s.state().players[0].hand.len();
        rapid_draw(&mut s);
        // 60 to Makuhita's 80 HP: no Knock Out, and the turn goes on with a second attack.
        assert_eq!(s.pause(), &Pause::Commands(0));
        assert_eq!(verdict(&s, Command::Attack { attack: RAPID_DRAW }), Some(Ok(())));
        rapid_draw(&mut s);
        // 4 drawn, and the Prize card for the Knock Out below.
        assert_eq!(s.state().players[0].hand.len(), hand + 4 + 1);
        assert_eq!(attacks(&s), 2);
        // The second Rapid Draw Knocks Out Makuhita (120 damage), and with no Benched Pokémon
        // the opponent has none left: the game is over.
        assert!(s.state().result.is_some());
        assert_checks(&s);
    }

    #[test]
    fn without_festival_grounds_the_turn_ends_after_one_attack() {
        let mut s = seaking_ready(0);
        rapid_draw(&mut s);
        assert_eq!(attacks(&s), 1);
        assert!(
            s.record()
                .nodes
                .iter()
                .any(|n| n.action.kind == ActionKind::EndTurn { player: 0 })
        );
        assert_ne!(s.pause(), &Pause::Commands(0));
        assert_checks(&s);
    }

    #[test]
    fn between_the_attacks_only_a_second_attack_or_ending_the_turn() {
        let mut s = seaking_ready(0);
        play_festival_grounds(&mut s);
        rapid_draw(&mut s);
        let makuhita = in_hand(&s, MAKUHITA)[0];
        let legal: Vec<Command> = s
            .legal_commands()
            .into_iter()
            .filter(|(_, v)| v.is_ok())
            .map(|(c, _)| c)
            .collect();
        assert_eq!(
            legal,
            vec![Command::Attack { attack: RAPID_DRAW }, Command::EndTurn]
        );
        assert_eq!(
            s.submit(Command::PlayBasic { card: makuhita }),
            Err(Reason::AlreadyAttacked)
        );
        s.submit(Command::EndTurn).unwrap();
        assert_eq!(attacks(&s), 1);
        assert_checks(&s);
    }

    #[test]
    fn there_is_no_third_attack() {
        let mut s = seaking_ready(1);
        play_festival_grounds(&mut s);
        rapid_draw(&mut s);
        rapid_draw(&mut s);
        // The second Rapid Draw Knocked Out Makuhita: they promote, then the turn ends.
        assert_eq!(attacks(&s), 2);
        assert!(
            s.record()
                .nodes
                .iter()
                .any(|n| n.action.kind == ActionKind::EndTurn { player: 0 })
        );
        assert_ne!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn the_second_attacks_cost_is_checked_again() {
        let mut s = seaking_ready(0);
        play_festival_grounds(&mut s);
        rapid_draw(&mut s);
        // A stand-in for an attack that discards its Energy.
        let water = s.state().players[0].active.as_ref().unwrap().attached[0];
        let s = with_in_discard(&s, &[water]);
        assert_eq!(
            verdict(&s, Command::Attack { attack: RAPID_DRAW }),
            Some(Err(Reason::AttackCostNotMet))
        );
    }

    #[test]
    fn a_confused_seaking_flips_again_for_the_second_attack() {
        let mut s = seaking_ready(0);
        play_festival_grounds(&mut s);
        rapid_draw(&mut s);
        // A stand-in for an effect that Confused it after the first attack.
        let mut s = with_conditions(&s, active(&s), &[ConditionKind::Confused]);
        s.submit(Command::Attack { attack: RAPID_DRAW }).unwrap();
        assert!(matches!(
            s.pause(),
            Pause::Chance(Chance {
                kind: ChanceKind::CoinFlip,
                ..
            })
        ));
    }

    #[test]
    fn a_seaking_no_longer_active_cant_attack_again() {
        let mut s = seaking_ready(0);
        play_festival_grounds(&mut s);
        let seaking = active(&s);
        // A Basic onto your Bench, then Rapid Draw.
        let makuhita = in_hand(&s, MAKUHITA)[0];
        s.submit(Command::PlayBasic { card: makuhita }).unwrap();
        rapid_draw(&mut s);
        // A stand-in for an attack that switches it out.
        let s = with_changes(
            &s,
            vec![ChangeKind::Switch {
                player: 0,
                bench: makuhita,
            }],
        );
        assert_ne!(active(&s), seaking);
        assert_ne!(s.pause(), &Pause::Commands(0));
        assert!(
            s.record()
                .nodes
                .iter()
                .any(|n| n.action.kind == ActionKind::EndTurn { player: 0 })
        );
    }
}
