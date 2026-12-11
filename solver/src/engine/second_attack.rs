//! A second attack in one turn (ticket M8 07, `docs/engine.md`, "A second attack"): Festival
//! Lead's "If the first attack Knocks Out your opponent's Active Pokémon, you may attack again
//! after your opponent chooses a new Active Pokémon." After the first attack the check ladder
//! runs as usual (Knock Out, prizes, promote), then `Attack` is offered again beside `EndTurn`.

use crate::cards::testing::*;
use crate::engine::{Command, Outcome, Pause, Session};
use crate::game::action::ActionKind;

const SEAKING: &str = "PRE-21"; // Rapid Draw {C}, 60: "Draw 2 cards."
const GOLDEEN: &str = "PRE-20";
const FESTIVAL_GROUNDS: &str = "PRE-108";
const WATER: &str = "MEE-3";
const MAKUHITA: &str = "MEG-72"; // 80 HP

fn kinds(s: &Session, from: usize) -> Vec<ActionKind> {
    s.record().nodes[from..]
        .iter()
        .map(|n| n.action.kind.clone())
        .collect()
}

#[test]
fn after_a_knock_out_the_opponent_promotes_then_the_second_attack_is_offered() {
    let s = facing_going_second(
        &[GOLDEEN, SEAKING, WATER, FESTIVAL_GROUNDS],
        0,
        &[MAKUHITA, MAKUHITA],
        1,
    );
    let s = with_on_active(&s, 0, &[SEAKING, WATER]);
    // 30 damage already on their Makuhita: Rapid Draw's 60 Knocks it Out.
    let target = opponents_active(&s);
    let mut s = with_damage(&s, target, 30);
    let card = in_hand(&s, FESTIVAL_GROUNDS)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let benched = s.state().players[1].bench[0].stack[0];
    let at = s.record().nodes.len();

    s.submit(Command::Attack { attack: 0 }).unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
    // Your prizes are all Makuhita, so taking one is no chance.

    // Knock Out, prizes, their promote, and the turn goes on.
    let after = kinds(&s, at);
    assert!(matches!(after[0], ActionKind::Attack { player: 0, .. }));
    assert!(matches!(after[1], ActionKind::KnockOut { .. }), "{after:?}");
    assert!(matches!(
        after.last(),
        Some(ActionKind::Promote { player: 1, pokemon }) if *pokemon == benched
    ));
    assert!(!after.iter().any(|k| matches!(k, ActionKind::EndTurn { .. })));
    assert_eq!(s.pause(), &Pause::Commands(0));
    let legal: Vec<Command> = s
        .legal_commands()
        .into_iter()
        .filter(|(_, v)| v.is_ok())
        .map(|(c, _)| c)
        .collect();
    assert_eq!(legal, vec![Command::Attack { attack: 0 }, Command::EndTurn]);

    // The second attack hits the new Active.
    s.submit(Command::Attack { attack: 0 }).unwrap();
    s.call(Outcome::Cards(prints(&[MAKUHITA, MAKUHITA]))).unwrap();
    assert_eq!(s.state().players[1].active.as_ref().unwrap().counters, 6);
    assert_checks(&s);
}
