//! The line rules' answer as a table for the owner's review (tickets M6a 05 and 07), read off
//! the line tree: the line (the best option at each decision, every step, a forced discard
//! included), every option before its first draw with its odds (a nested option names its
//! parent's), and each group of that draw with its chance, its value, its name by its outs, an
//! example hand and the group's line. Printed from a test run on request, never by the site.

use std::fmt::Write;

use crate::card_data::Cards;
use crate::engine::{ChoiceKind, Command, Outcome, Pause, Pick, Session};

use super::rules::attempt_traced;
use super::{Attempt, GoalAnswer, GroupCards, LineOption, LineStep, OptionPlay, Question, Slot, SolveError};

/// The table of the question's answer by the line rules, giving up past `max_positions`.
pub fn rules_table(q: &Question, max_positions: u64) -> Result<String, SolveError> {
    let (attempt, start) = attempt_traced(q, max_positions)?;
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
    let _ = writeln!(out, "\nThe line (the best option at each decision):");
    let (words, s, step) = steps(&start, &tree.root);
    for w in &words {
        let _ = writeln!(out, "  {w}");
    }
    let mut options = Vec::new();
    options_before_the_draw(q.cards, &tree.root, "", &mut options);
    if !options.is_empty() {
        let _ = writeln!(out, "\nOptions before the draw (* the best):");
        out.push_str(&options.concat());
    }
    if let LineStep::Chance { outcomes, no_way, .. } = step {
        let _ = writeln!(
            out,
            "\nThe draw's groups (chance, value, the group by its outs: an example hand drawn, the group's line):"
        );
        for branch in outcomes {
            let mut at = s.clone();
            at.call(branch.outcome.clone()).expect("a group's example");
            let mut name = branch
                .group
                .as_deref()
                .map_or_else(String::new, |g| group_words(q.cards, g));
            if let Some(n) = branch.groups {
                name = format!("{name} ({n} groups)");
            }
            let _ = writeln!(
                out,
                "  {:>7}  {:>7}  {name}: {}",
                percent(branch.chance),
                percent(branch.odds),
                outcome_words(&at, &branch.outcome)
            );
            if let Some(next) = &branch.next {
                let (words, _, _) = steps(&at, next);
                let _ = writeln!(out, "                    {}", words.join(" → "));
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

/// A line's steps in words up to its end or its next draw (the best option at each decision,
/// its options listed), the session there and the step it stops at.
fn steps<'a, 's>(s: &Session<'s>, mut step: &'a LineStep) -> (Vec<String>, Session<'s>, &'a LineStep) {
    let mut s = s.clone();
    let mut words = Vec::new();
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                words.push(command_words(&s, command));
                let card = command_card(command);
                let before = discard(&s);
                if s.submit(command.clone()).is_err() {
                    break;
                }
                words.extend(forced_discard(&s, &before, card));
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                words.push(choice_words(&s, picks));
                if s.answer(picks).is_err() {
                    break;
                }
                step = next;
            }
            LineStep::Options { options, .. } => {
                let listed: Vec<String> = options
                    .iter()
                    .map(|o| format!("{} {}", option_words(s.card_data(), o), percent(o.odds)))
                    .collect();
                words.push(format!("[options: {}]", listed.join(" | ")));
                step = &options[0].line;
            }
            LineStep::Chance { .. } => {
                words.push(chance_words(&s, step));
                break;
            }
            LineStep::End { reached } => {
                words.push(
                    if *reached {
                        "the goal holds"
                    } else {
                        "can't reach the goal"
                    }
                    .into(),
                );
                break;
            }
        }
    }
    (words, s, step)
}

/// Every option before the line's first draw, under each option the ones its line offers,
/// named after their parent ("Judge: play Ultra Ball").
fn options_before_the_draw(cards: &Cards, step: &LineStep, parent: &str, out: &mut Vec<String>) {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => {
            options_before_the_draw(cards, next, parent, out)
        }
        LineStep::Options { options, .. } => {
            for (i, option) in options.iter().enumerate() {
                let mark = if i == 0 { '*' } else { ' ' };
                let words = option_words(cards, option);
                out.push(format!("  {mark} {:>7}  {parent}{words}\n", percent(option.odds)));
            }
            for option in options {
                let name = format!("{parent}{}: ", card_name(cards, &option.print));
                options_before_the_draw(cards, &option.line, &name, out);
            }
        }
        LineStep::Chance { .. } | LineStep::End { .. } => {}
    }
}

/// An option in words: "play Ultra Ball", "keep Ultra Ball for the shuffle".
fn option_words(cards: &Cards, option: &LineOption) -> String {
    let name = card_name(cards, &option.print);
    let words = match option.play {
        OptionPlay::Play => format!("play {name}"),
        OptionPlay::Bench => format!("bench {name}"),
        OptionPlay::UseAbility => format!("use {name}'s Ability"),
        OptionPlay::Take => format!("take {name}"),
        OptionPlay::TakeNothing => "take nothing".into(),
        OptionPlay::Keep => format!("keep {name} for the shuffle"),
        OptionPlay::KeepAbility => format!("use {name}'s Ability after the Supporter"),
        OptionPlay::Attach => format!("attach {name}"),
        OptionPlay::KeepAttach => format!("attach {name} after the Supporter"),
        OptionPlay::Retreat => format!("retreat into {name}"),
    };
    match &option.target {
        None => words,
        Some(target) => {
            let slot = match target.slot {
                Slot::Active => "Active".to_string(),
                Slot::Bench(n) => format!("Bench {n}"),
            };
            match option.play {
                OptionPlay::Attach => format!("{words} to {} ({slot})", card_name(cards, &target.print)),
                OptionPlay::Play => format!("{words} onto {} ({slot})", card_name(cards, &target.print)),
                _ => format!("{words} ({slot})"),
            }
        }
    }
}

/// A draw group by its outs: "Riolu, a search for Solrock", "no outs".
fn group_words(cards: &Cards, group: &[GroupCards]) -> String {
    if group.is_empty() {
        return "no outs".into();
    }
    group
        .iter()
        .map(|g| {
            let mut names: Vec<String> = Vec::new();
            for print in &g.prints {
                let name = card_name(cards, print);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            if names.len() > 2 && !g.search && !g.one_of {
                return format!(
                    "{} other {}",
                    g.count,
                    if g.count == 1 { "card" } else { "cards" }
                );
            }
            let names = names.join(" or ");
            match (g.search, g.count) {
                (false, 1) => names,
                (false, n) => format!("{n} {names}"),
                (true, 1) => format!("a search for {names}"),
                (true, n) => format!("{n} searches for {names}"),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every discard pile's cards.
fn discard(s: &Session) -> Vec<crate::game::Id> {
    s.state().players.iter().flat_map(|p| p.discard.clone()).collect()
}

/// The cards a command discarded with no choice asked (Lunar Cycle's cost with one Basic
/// Fighting Energy in hand), other than the card played.
fn forced_discard(s: &Session, before: &[crate::game::Id], card: Option<crate::game::Id>) -> Option<String> {
    if matches!(s.pause(), Pause::Choice(c) if c.kind == ChoiceKind::Discard) {
        return None;
    }
    let names: Vec<String> = s
        .state()
        .players
        .iter()
        .flat_map(|p| p.discard.iter())
        .filter(|id| !before.contains(id) && Some(**id) != card)
        .map(|id| name(s, *id))
        .collect();
    (!names.is_empty()).then(|| format!("discard {} (the only choice)", names.join(", ")))
}

fn command_card(command: &Command) -> Option<crate::game::Id> {
    match command {
        Command::PlayCard { card } | Command::PlayBasic { card } => Some(*card),
        _ => None,
    }
}

fn card_name(cards: &Cards, print: &str) -> String {
    cards
        .of_print(print)
        .map_or_else(|| print.to_string(), |c| c.name.clone())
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
