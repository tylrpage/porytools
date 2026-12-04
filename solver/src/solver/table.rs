//! The line rules' answer as a table for the owner's review (ticket M6a 05): the line, the
//! options valued before its first draw with their odds, and each draw group of that draw with
//! its chance, its value and how it was valued (the group's own line). Printed from a test run
//! on request, never by the site.

use std::fmt::Write;

use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick, Session};

use super::rules::{OptionNote, attempt_traced};
use super::{Attempt, GoalAnswer, LineStep, Question, SolveError};

/// The table of the question's answer by the line rules, giving up past `max_positions`.
pub fn rules_table(q: &Question, max_positions: u64) -> Result<String, SolveError> {
    let (attempt, options, start) = attempt_traced(q, max_positions)?;
    let mut out = String::new();
    let (odds, tree, positions) = match attempt {
        Attempt::Answer {
            answer: GoalAnswer::Odds { odds, tree, .. },
            positions,
        } => (odds, tree, positions),
        other => return Ok(format!("{other:?}\n")),
    };
    let start = start.expect("an answer has its session");
    let _ = writeln!(out, "Odds {}, {positions} positions", percent(odds));
    let _ = writeln!(out, "\nThe line:");
    let mut s = start.clone();
    let mut step = &tree.root;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                let _ = writeln!(out, "  {}", command_words(&s, command));
                s.submit(command.clone()).expect("the line's command");
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                let _ = writeln!(out, "  {}", choice_words(&s, picks));
                s.answer(picks).expect("the line's answer");
                step = next;
            }
            LineStep::End { reached } => {
                let _ = writeln!(
                    out,
                    "  end ({})",
                    if *reached { "reached" } else { "not reached" }
                );
                break;
            }
            LineStep::Chance { .. } => {
                let _ = writeln!(out, "  {}", chance_words(&s, step));
                break;
            }
        }
    }
    if !options.is_empty() {
        let _ = writeln!(out, "\nOptions valued before the draw (* kept):");
        for OptionNote {
            level,
            label,
            odds,
            kept,
        } in &options
        {
            let indent = "  ".repeat(*level as usize);
            let mark = if *kept { '*' } else { ' ' };
            let _ = writeln!(out, "  {indent}{mark} {:>7}  {label}", percent(*odds));
        }
    }
    if let LineStep::Chance { outcomes, no_way, .. } = step {
        let _ = writeln!(
            out,
            "\nThe draw's groups (chance, value, an example hand drawn, the group's line):"
        );
        for branch in outcomes {
            let mut at = s.clone();
            at.call(branch.outcome.clone()).expect("a group's example");
            let _ = writeln!(
                out,
                "  {:>7}  {:>7}  {}",
                percent(branch.chance),
                percent(branch.odds),
                outcome_words(&at, &branch.outcome)
            );
            if let Some(next) = &branch.next {
                let _ = writeln!(out, "                    {}", group_line(&at, next));
            }
        }
        if let Some(no_way) = no_way {
            let _ = writeln!(
                out,
                "  {:>7}  {:>7}  no way: {} groups",
                percent(no_way.chance),
                percent(0.0),
                no_way.count
            );
        }
    }
    Ok(out)
}

/// A group's line in words, up to its end or its next draw.
fn group_line(s: &Session, step: &LineStep) -> String {
    let mut s = s.clone();
    let mut words = Vec::new();
    let mut step = step;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                words.push(command_words(&s, command));
                if s.submit(command.clone()).is_err() {
                    break;
                }
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                words.push(choice_words(&s, picks));
                if s.answer(picks).is_err() {
                    break;
                }
                step = next;
            }
            LineStep::Chance { .. } => {
                words.push(chance_words(&s, step));
                break;
            }
            LineStep::End { reached } => {
                if words.is_empty() {
                    words.push(
                        if *reached {
                            "the goal holds"
                        } else {
                            "nothing to play"
                        }
                        .into(),
                    );
                }
                break;
            }
        }
    }
    words.join(" → ")
}

fn percent(p: f64) -> String {
    format!("{:.2}%", p * 100.0)
}

fn name(s: &Session, id: crate::game::Id) -> String {
    s.card(id).map_or_else(|| format!("#{id}"), |c| c.name.clone())
}

fn print_name(s: &Session, print: &str) -> String {
    s.card_data()
        .of_print(print)
        .map_or_else(|| print.to_string(), |c| c.name.clone())
}

fn command_words(s: &Session, command: &Command) -> String {
    match command {
        Command::PlayCard { card } => format!("play {}", name(s, *card)),
        Command::PlayBasic { card } => format!("bench {}", name(s, *card)),
        Command::UseAbility { pokemon } => {
            let top = s
                .state()
                .players
                .iter()
                .flat_map(|p| p.active.iter().chain(&p.bench))
                .find(|pk| pk.stack[0] == *pokemon)
                .and_then(|pk| pk.stack.last().copied())
                .unwrap_or(*pokemon);
            format!("use {}'s Ability", name(s, top))
        }
        Command::AttachEnergy { card, onto } => format!("attach {} to {}", name(s, *card), name(s, *onto)),
        other => format!("{other:?}"),
    }
}

fn choice_words(s: &Session, picks: &[Pick]) -> String {
    let kind = match s.pause() {
        Pause::Choice(choice) => Some(choice.kind),
        _ => None,
    };
    let names: Vec<String> = picks
        .iter()
        .map(|pick| match pick {
            Pick::Print(print) => print_name(s, print),
            Pick::Card(id) => name(s, *id),
            other => format!("{other:?}"),
        })
        .collect();
    let verb = match kind {
        Some(ChoiceKind::Search) => "take",
        Some(ChoiceKind::Discard) => "discard",
        Some(ChoiceKind::May) => "yes:",
        _ => "answer",
    };
    if names.is_empty() {
        format!("{verb} nothing")
    } else {
        format!("{verb} {}", names.join(", "))
    }
}

/// A chance step in words: what draws, how many groups, and its odds.
fn chance_words(s: &Session, step: &LineStep) -> String {
    let LineStep::Chance {
        odds,
        outcomes,
        no_way,
        ..
    } = step
    else {
        return String::new();
    };
    let count = match s.pause() {
        Pause::Chance(chance) => match &chance.kind {
            crate::engine::ChanceKind::Cards { count, .. } => format!("draw {count}"),
            other => format!("{other:?}"),
        },
        _ => "a chance".into(),
    };
    let groups = outcomes.len() as u32 + no_way.map_or(0, |n| n.count);
    format!("{count}: {groups} groups, {}", percent(*odds))
}

/// An example hand drawn, by name, with counts ("Riolu, Psychic Energy ×5").
fn outcome_words(s: &Session, outcome: &Outcome) -> String {
    let Outcome::Cards(prints) = outcome else {
        return format!("{outcome:?}");
    };
    let mut counted: Vec<(String, u32)> = Vec::new();
    for print in prints {
        let name = print_name(s, print);
        match counted.iter_mut().find(|(n, _)| *n == name) {
            Some((_, k)) => *k += 1,
            None => counted.push((name, 1)),
        }
    }
    counted
        .into_iter()
        .map(|(n, k)| if k > 1 { format!("{n} ×{k}") } else { n })
        .collect::<Vec<_>>()
        .join(", ")
}
