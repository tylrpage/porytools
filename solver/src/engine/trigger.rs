//! Triggered effects (`docs/engine.md`, "Effect kinds", "Trigger points"): Abilities that
//! fire by themselves on what an action did, rather than by a command.
//!
//! Which triggers are waiting is worked out from the history, as the rest of the turn is:
//! the ones the latest action fired, less those resolved since (their `useAbility`) or
//! declined ("you may", which leaves no action), and less those that can't be used now (a
//! limit reached by an earlier one). They resolve before the check ladder. A player with
//! several at once chooses the order (a `TriggerOrder` choice); the turn player's resolve
//! first.

use crate::game::action::{ActionKind, ChangeKind, Zone};
use crate::game::state::Step as HistoryStep;
use crate::game::{Id, Player};

use super::effect::{ability, ability_steps, check_use};
use super::{Choice, ChoiceKind, EngineError, Input, Pause, Pick, Session, Step};

/// What makes a triggered Ability fire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// "When you play this Pokémon from your hand onto your Bench": a `playBasic` of it.
    PlayedFromHandToBench,
    /// "When you play this Pokémon from your hand to evolve 1 of your Pokémon": an `evolve`
    /// of it, or a card effect putting it from the hand onto a Pokémon (Rare Candy, owner
    /// 2026-12-04).
    PlayedFromHandToEvolve,
}

/// A trigger waiting to resolve: its controller, the Pokémon (by bottom card), and the node
/// of the action that fired it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pending {
    player: Player,
    pokemon: Id,
    source: usize,
}

/// The next trigger step, if any trigger is waiting.
pub(super) fn next(s: &Session) -> Option<Step> {
    let pending = pending(s);
    let turn_player = s.state.turn_player()?;
    for player in [turn_player, 1 - turn_player] {
        let mine: Vec<Pending> = pending.iter().copied().filter(|t| t.player == player).collect();
        match mine[..] {
            [] => {}
            [Pending { pokemon, source, .. }] => {
                return Some(Step::Trigger {
                    player,
                    pokemon,
                    source,
                });
            }
            [Pending { source, .. }, ..] => {
                return Some(Step::OrderTriggers {
                    player,
                    pokemon: mine.iter().map(|t| t.pokemon).collect(),
                    source,
                });
            }
        }
    }
    None
}

fn pending(s: &Session) -> Vec<Pending> {
    let mut resolved = Vec::new();
    for step in s.state.history.iter().rev() {
        if let ActionKind::UseAbility { pokemon, .. } = step.action.kind {
            resolved.push(pokemon);
            continue;
        }
        return fired(s, step)
            .into_iter()
            .filter(|t| !resolved.contains(&t.pokemon))
            .filter(|t| !s.declined_triggers.contains(&(t.source, t.pokemon)))
            .filter(|t| {
                ability(s, t.player, t.pokemon).is_ok_and(|a| check_use(s, t.player, t.pokemon, a).is_ok())
            })
            .collect();
    }
    Vec::new()
}

/// The triggers an action fired: each Pokémon in play whose Ability's trigger matches.
fn fired(s: &Session, step: &HistoryStep) -> Vec<Pending> {
    // The cards played from the hand by the action, with the trigger each one fires.
    let (player, trigger) = match step.action.kind {
        ActionKind::PlayBasic { player, .. } => (player, Trigger::PlayedFromHandToBench),
        // Cards put onto a stack come from the hand: an evolve, or Rare Candy in a `playCard`.
        ActionKind::Evolve { player, .. } | ActionKind::PlayCard { player, .. } => {
            (player, Trigger::PlayedFromHandToEvolve)
        }
        _ => return Vec::new(),
    };
    step.action
        .changes
        .iter()
        .filter_map(|c| match (&c.kind, trigger) {
            (ChangeKind::Move { cards, to }, Trigger::PlayedFromHandToBench) if to.zone == Zone::Bench => {
                Some(cards)
            }
            (ChangeKind::Move { cards, to }, Trigger::PlayedFromHandToEvolve)
                if matches!(to.zone, Zone::Stack { .. }) =>
            {
                Some(cards)
            }
            _ => None,
        })
        .flatten()
        .filter(|&&pokemon| ability(s, player, pokemon).is_ok_and(|a| a.trigger == Some(trigger)))
        .map(|&pokemon| Pending {
            player,
            pokemon: super::turn::bottom(s, player, pokemon),
            source: step.node,
        })
        .collect()
}

pub(super) fn exec(s: &mut Session, step: Step) -> Result<Option<Pause>, EngineError> {
    match step {
        Step::OrderTriggers {
            player, ref pokemon, ..
        } => {
            let choice = Choice {
                player,
                kind: ChoiceKind::TriggerOrder,
                options: pokemon.iter().copied().map(Pick::Card).collect(),
                min: 1,
                max: 1,
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        Step::Trigger { player, pokemon, .. } => {
            let may = ability(s, player, pokemon).is_ok_and(|a| a.may);
            if !may {
                use_it(s, player, pokemon);
                return Ok(None);
            }
            let choice = Choice {
                player,
                kind: ChoiceKind::May,
                options: vec![Pick::Card(pokemon)],
                min: 0,
                max: 1,
                only: Vec::new(),
            };
            s.wait(step, Pause::Choice(choice))
        }
        step => unreachable!("{step:?} isn't a trigger step"),
    }
}

pub(super) fn resume(s: &mut Session, step: Step, input: Input) -> Result<(), EngineError> {
    let Input::Picks(picks) = input else {
        unreachable!("a trigger step waits for a choice");
    };
    match step {
        Step::OrderTriggers { player, source, .. } => {
            let [Pick::Card(pokemon)] = picks[..] else {
                unreachable!("an order choice picks 1 Pokémon");
            };
            s.queue.push_front(Step::Trigger {
                player,
                pokemon,
                source,
            });
        }
        Step::Trigger {
            player,
            pokemon,
            source,
        } => {
            if picks.is_empty() {
                s.declined_triggers.push((source, pokemon));
            } else {
                use_it(s, player, pokemon);
            }
        }
        step => unreachable!("{step:?} doesn't wait for a choice"),
    }
    Ok(())
}

/// The Ability's `useAbility` and its script, ahead of anything else queued.
fn use_it(s: &mut Session, player: Player, pokemon: Id) {
    for step in ability_steps(s, player, pokemon).into_iter().rev() {
        s.queue.push_front(step);
    }
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::engine::{Choice, ChoiceKind, Pause, Pick, Session};
    use crate::game::Id;
    use crate::game::action::{Action, ActionKind, Change, ChangeKind, Loc, Note, Zone};
    use crate::game::record::{Contents, Node};

    const MEOWTH_EX: &str = "POR-62";
    const MAKUHITA: &str = "MEG-72";
    const LILLIE: &str = "ASC-192";
    const FIGHTING: &str = "MEE-14";

    fn deck() -> Contents {
        vec![
            (MEOWTH_EX.into(), 4),
            (MAKUHITA.into(), 4),
            (LILLIE.into(), 4),
            (FIGHTING.into(), 48),
        ]
    }

    /// Your turn 1 after one `playBasic` that put both Meowth ex in your hand onto your Bench,
    /// reopened there. No card does that yet: it's a stand-in for an action that fires two of
    /// your triggers at once.
    fn two_fired_at_once() -> (Session<'static>, Id, Id) {
        let hand = [
            MAKUHITA, MEOWTH_EX, MEOWTH_EX, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
        ];
        let s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let [a, b] = in_hand(&s, MEOWTH_EX)[..] else {
            panic!()
        };
        let to_bench = |card| Change {
            kind: ChangeKind::Move {
                cards: vec![card],
                to: Loc {
                    zone: Zone::Bench,
                    player: None,
                },
            },
            note: Note::default(),
        };
        let mut record = s.record().clone();
        record.nodes.push(Node {
            parent: None,
            label: None,
            called: false,
            action: std::sync::Arc::new(Action {
                kind: ActionKind::PlayBasic { player: 0, card: a },
                changes: vec![to_bench(a), to_bench(b)],
                note: Note::default(),
            }),
        });
        let last = record.nodes.len() - 1;
        let s = Session::at(cards(), record, Some(last), s.passive(), 1).unwrap();
        (s, a, b)
    }

    fn choice(kind: ChoiceKind, options: &[Id], min: u32) -> Pause {
        Pause::Choice(Choice {
            player: 0,
            kind,
            options: options.iter().copied().map(Pick::Card).collect(),
            min,
            max: 1,
            only: Vec::new(),
        })
    }

    #[test]
    fn two_triggers_at_once_give_their_controller_an_order_choice() {
        let (mut s, a, b) = two_fired_at_once();
        assert_eq!(s.pause(), &choice(ChoiceKind::TriggerOrder, &[a, b], 1));

        // The one chosen resolves first: declined, the other is next, with no order to choose.
        s.answer(&[Pick::Card(b)]).unwrap();
        assert_eq!(s.pause(), &choice(ChoiceKind::May, &[b], 0));
        s.answer(&[]).unwrap();
        assert_eq!(s.pause(), &choice(ChoiceKind::May, &[a], 0));
        s.answer(&[Pick::Card(a)]).unwrap();
        s.answer(&[Pick::Print(LILLIE.into())]).unwrap();
        assert_eq!(s.pause(), &Pause::Commands(0));
    }

    #[test]
    fn a_trigger_that_can_no_longer_be_used_when_its_turn_comes_is_skipped() {
        let (mut s, a, _) = two_fired_at_once();
        s.answer(&[Pick::Card(a)]).unwrap();
        s.answer(&[Pick::Card(a)]).unwrap();
        s.answer(&[Pick::Print(LILLIE.into())]).unwrap();

        // Only 1 Last-Ditch Ability a turn: the other Meowth ex isn't offered its own.
        assert_eq!(s.pause(), &Pause::Commands(0));
        let node = s.record().nodes.last().unwrap();
        assert_eq!(
            node.action.kind,
            ActionKind::UseAbility {
                player: 0,
                pokemon: a
            }
        );
    }
}
