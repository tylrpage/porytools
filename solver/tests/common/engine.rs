//! A small scripted driver for engine tests and the engine Sample (ticket M4 03).

use porytools_solver::engine::{ChoiceKind, Command, Pause, Pick, Session};
use porytools_solver::game::action::Coin;

/// Plays on until `stop` holds or the game is over, with a fixed script: call heads, the
/// coin flip's winner goes first, every chance rolled, every extra draw and "may" taken; the first
/// Basic that can attack as the Active (else the first Basic), nothing on the Bench; on each
/// turn, every Basic it can onto the Bench, every evolution it can, a retreat when the
/// Active has no vanilla attack and a Benched Pokémon does (the first Energy pay the cost),
/// an Energy onto the Active, the first attack whose cost is met, else end the turn.
pub fn drive_until(s: &mut Session, stop: impl Fn(&Session) -> bool) {
    while !stop(s) {
        match s.pause().clone() {
            Pause::Choice(c) => {
                let picks = match c.kind {
                    ChoiceKind::CallCoin => vec![Pick::Coin(Coin::Heads)],
                    ChoiceKind::GoFirst => vec![Pick::Player(c.player)],
                    ChoiceKind::MulliganDraws => vec![c.options.last().unwrap().clone()],
                    ChoiceKind::RetreatCost
                    | ChoiceKind::Discard
                    | ChoiceKind::Benched
                    | ChoiceKind::OpponentsBenched
                    | ChoiceKind::InPlay
                    | ChoiceKind::Evolution
                    | ChoiceKind::Promote
                    | ChoiceKind::TriggerOrder
                    | ChoiceKind::Devolve
                    | ChoiceKind::Attached
                    | ChoiceKind::Mode => c.options[..c.min as usize].to_vec(),
                    ChoiceKind::Search | ChoiceKind::May => c.options[..c.max as usize].to_vec(),
                };
                s.answer(&picks).unwrap();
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
    let me = &s.state().players[player as usize];
    let active = me.active.as_ref().map(|pk| pk.stack.clone()).unwrap_or_default();
    // Whether a Pokémon's top card has an attack the engine runs (a vanilla one).
    let can_attack = |stack: &[u32]| {
        stack
            .last()
            .and_then(|&top| s.card(top))
            .is_some_and(|c| c.attacks.iter().any(|a| a.text.is_empty() && a.damage.is_some()))
    };
    let attackers: Vec<u32> = me
        .bench
        .iter()
        .filter(|pk| can_attack(&pk.stack))
        .map(|pk| pk.stack[0])
        .collect();
    let pick = legal
        .iter()
        .find(|c| matches!(c, Command::PlayBasic { .. }))
        .or_else(|| legal.iter().find(|c| matches!(c, Command::Evolve { .. })))
        .or_else(|| {
            legal.iter().find(
                |c| matches!(c, Command::Retreat { to } if !can_attack(&active) && attackers.contains(to)),
            )
        })
        .or_else(|| {
            legal
                .iter()
                .find(|c| matches!(c, Command::AttachEnergy { onto, .. } if active.contains(onto)))
        })
        .or_else(|| legal.iter().find(|c| matches!(c, Command::Attack { .. })));
    pick.cloned().unwrap_or(Command::EndTurn)
}
