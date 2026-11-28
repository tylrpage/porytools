//! A small scripted driver for engine tests and the engine Sample (ticket M4 03).

use porytools_solver::engine::{ChoiceKind, Command, Pause, Pick, Session};
use porytools_solver::game::action::Coin;

/// Plays on until `stop` holds or the game is over, with a fixed script: call heads, the
/// coin flip's winner goes first, every chance rolled, every extra draw taken; the first
/// Basic that can attack as the Active (else the first Basic), nothing on the Bench; on each
/// turn, every Basic it can onto the Bench, an Energy onto the Active, the first attack whose
/// cost is met, else end the turn.
pub fn drive_until(s: &mut Session, stop: impl Fn(&Session) -> bool) {
    while !stop(s) {
        match s.pause().clone() {
            Pause::Choice(c) => {
                let pick = match c.kind {
                    ChoiceKind::CallCoin => Pick::Coin(Coin::Heads),
                    ChoiceKind::GoFirst => Pick::Player(c.player),
                    ChoiceKind::MulliganDraws => *c.options.last().unwrap(),
                };
                s.answer(&[pick]).unwrap();
            }
            Pause::Chance(_) => s.roll().unwrap(),
            Pause::Commands(player) => {
                let command = next_command(s, player);
                s.submit(command).unwrap();
            }
            Pause::Ended => return,
            Pause::Stopped(e) => panic!("{e:?}"),
        }
    }
}

fn next_command(s: &Session, player: u8) -> Command {
    let legal: Vec<Command> = s
        .legal_commands()
        .into_iter()
        .filter(|(_, verdict)| verdict.is_ok())
        .map(|(c, _)| c)
        .collect();
    if let Some(Command::PlaceStart { .. }) = legal.first() {
        let basics: Vec<u32> = legal
            .iter()
            .filter_map(|c| match c {
                Command::PlaceStart { active, .. } => *active,
                _ => None,
            })
            .collect();
        let can_attack = |id: &u32| {
            s.card(*id)
                .is_some_and(|c| c.attacks.iter().any(|a| a.text.is_empty() && a.damage.is_some()))
        };
        let active = basics.iter().copied().find(can_attack).unwrap_or(basics[0]);
        return Command::PlaceStart {
            active: Some(active),
            bench: vec![],
        };
    }
    let active = s.state().players[player as usize]
        .active
        .as_ref()
        .map(|pk| pk.stack.clone())
        .unwrap_or_default();
    let pick = legal
        .iter()
        .find(|c| matches!(c, Command::PlayBasic { .. }))
        .or_else(|| {
            legal
                .iter()
                .find(|c| matches!(c, Command::AttachEnergy { onto, .. } if active.contains(onto)))
        })
        .or_else(|| legal.iter().find(|c| matches!(c, Command::Attack { .. })));
    pick.cloned().unwrap_or(Command::EndTurn)
}
