//! The solver section of an Analysis report (`docs/solver.md`, "The report's solver section"):
//! what debugging a report needs without reproducing it first. An answer's section has each
//! draw on its line tree with its groups and the source of each; a failed run's has the
//! harmless stack where its error was raised, and for `NotExact` the card and the draw.
//!
//! The line rules attach each draw's report to its chance step while they build it
//! (`LineStep::Chance::report`, never serialized), and `take_draws` moves the reports of the
//! chosen tree into the section, each with the line that leads to it in words.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::line::{ChanceStep, GroupCards, LineStep};
use crate::card_data::Cards;
use crate::engine::{Command, Outcome, Pick, Session};
use crate::game::{Id, Print};

/// The solver section of a report.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SolverReport {
    /// Each draw on the answer's line tree, in the tree's order (a draw before the draws inside
    /// its groups, the options in order). Empty on an error.
    #[serde(default)]
    pub draws: Vec<DrawReport>,
    /// On an error: the harmless stack where it was raised, the prints each draw the line was
    /// inside counted together as harmless, outermost first (empty: no draw yet, or no error).
    #[serde(default)]
    pub harmless: Vec<Vec<Print>>,
    /// On a `NotExact` error: the card the draw counts apart and the draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub not_exact: Option<NotExact>,
    /// On a Too big answer: the widest draw the line rules built and how far they got.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub too_big: Option<TooBigReport>,
}

/// What a Too big answer names (`docs/solver.md`, "Running it"): the widest draw the line rules
/// built, how many draws they worked out, and the positions searched when they gave up.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TooBigReport {
    /// None when the rules built no draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub widest: Option<WidestDraw>,
    /// The draws whose groups were played (a draw answered from the table of draw values, or
    /// too wide for the positions left, isn't counted).
    pub draws: u32,
    #[ts(type = "number")]
    pub positions: u64,
    /// The memory the page allows ran out before the positions did (M6b 47).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub memory: bool,
}

/// A draw by its width: whose draw it is, how many cards it drew (or put in the prizes), and how
/// many draw groups it had that can happen.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WidestDraw {
    /// The card whose draw it is, by name.
    pub card: String,
    pub drawn: u32,
    #[ts(type = "number")]
    pub groups: u64,
}

/// A `NotExact` error's card and draw (`SolveError::NotExact`): `draw`'s draw counts `card`
/// apart from cards an earlier draw counted with it as harmless.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotExact {
    /// The card, by name.
    pub card: String,
    /// The card whose draw it is, by name.
    pub draw: String,
}

/// One draw of the line rules (rule 4), as they valued it: every group, before the tree shows
/// some as one.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DrawReport {
    /// The line that leads to it from the node, in words ("play Ultra Ball", "Lillie's
    /// Determination's draw: 1 Riolu"), one entry a step.
    pub line: Vec<String>,
    /// The card whose draw it is, by name (empty: the draw has no card, such as the turn's).
    pub card: String,
    /// A draw, or the `Prizes` chance of the line's first deck search.
    pub kind: ChanceStep,
    /// The prints it counts together as harmless: one bucket, never told apart.
    pub harmless: Vec<Print>,
    /// The harmless stack at it: the prints each earlier draw it is inside counted as
    /// harmless, outermost first. It counts each of them all together, or it is `NotExact`.
    pub stack: Vec<Vec<Print>>,
    /// Its groups with a chance, in the order the draw built them.
    pub groups: Vec<GroupReport>,
}

/// One draw group, as the line rules valued it.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct GroupReport {
    /// What makes it a group of its own: the cards it counts apart, by its outs (each entry's
    /// count and cards; empty: no out).
    pub cards: Vec<GroupCards>,
    pub chance: f64,
    /// Its value: how often its line reaches the goal (0 when unreached).
    pub odds: f64,
    /// The example hand its line was played on, by print in the order dealt.
    pub example: Outcome,
    /// How many of the cards it drew its line plays to thin the deck before the next draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub thinning: Option<u32>,
    /// Where its value comes from.
    pub source: GroupSource,
}

/// Where a draw group's value comes from.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", tag = "by")]
#[ts(export)]
pub enum GroupSource {
    /// Its line: the line rules that proposed its plays, in order, up to its next draw or the
    /// goal's check (a rule offering options proposed the options; each option's own line is
    /// its own).
    Line { rules: Vec<LineRule> },
    /// The engine refused its example hand or a step of its line (ADR 0007): unreached.
    Refused {
        card: String,
        step: String,
        reason: String,
    },
    /// No line reaches the goal from it (its ceiling is 0, `ceiling.rs`): unreached.
    Ceiling,
}

/// A line rule (`docs/solver.md`, "The line rules"), as a group's source names it.
#[derive(Serialize, Deserialize, TS, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LineRule {
    /// Rule 1: the goal holds, the turn ends.
    GoalHolds,
    /// Rule 2: a search for a missing goal card.
    GoalSearch,
    /// Rule 2: a search for an out (a searching out, or each kind of out as an option).
    OutSearch,
    /// Rule 2's line alone, taken because it reaches the goal as often as any line can.
    SearchesLine,
    /// Rule 3: a harmless play before a shuffle-and-draw Supporter.
    HarmlessPlay,
    /// Rule 3: a search played first or kept for the Supporter's shuffle.
    SearchPlayedOrKept,
    /// Rule 3: a costly thin made or kept for the Supporter's shuffle, the better kept (#121).
    CostlyThin,
    /// Rule 3: a drawing Ability used now or kept for after the Supporter's draw.
    AbilityNowOrKept,
    /// Rules 4 and 7: the shuffle-and-draw Supporters, each an option.
    Supporter,
    /// Rules 2 to 4 together: rule 2's line and the Supporter's, each an option.
    SearchesOrSupporter,
    /// Rule 5: a search that finds a drawing card, played first.
    SearchForADraw,
    /// Rule 5's order rules: rule 2's search before the drawing Ability.
    SearchBeforeTheDraw,
    /// Rule 5: the drawing Abilities usable now (with rule 2's search, by the order rules),
    /// each an option.
    DrawingAbility,
    /// Rule 7: each Supporter a search can take, an option.
    SupporterPick,
    /// Rule 2: each kind of out a search can take, an option.
    OutPick,
    /// Searches sharing a deck: taking nothing, so a later search can take the cards left.
    TakeNothing,
    /// A requirement of a way (#122): a Basic a way not spent requires in play, benched from
    /// the hand, or a search for it, played or held.
    Requirement,
    /// A board rule: a play toward a piece (bench, evolve, Rare Candy, switch, retreat,
    /// attach, accelerate, turning an effect off), made before any other rule.
    BoardPlay,
    /// No rule proposes a play: the line ends unreached.
    NoPlay,
}

/// Data a line step carries for the report while the rules build it: never serialized, and
/// never part of a step's equality (lines are compared by what they play).
#[derive(Clone, Debug)]
pub struct Annex<T>(pub Option<Box<T>>);

impl<T> Default for Annex<T> {
    fn default() -> Self {
        Annex(None)
    }
}

impl<T> PartialEq for Annex<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Moves the draw reports out of a tree from session `s` at its root, in the tree's order,
/// each with the line to it in words.
pub(super) fn take_draws(cards: &Cards, s: &Session, step: &mut LineStep) -> Vec<DrawReport> {
    let mut out = Vec::new();
    walk(cards, s, step, &mut Vec::new(), &mut out);
    out
}

fn walk(cards: &Cards, s: &Session, step: &mut LineStep, line: &mut Vec<String>, out: &mut Vec<DrawReport>) {
    let depth = line.len();
    let mut s = s.clone();
    let mut step = step;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                line.push(command_words(&s, command));
                if s.submit(command.clone()).is_err() {
                    break;
                }
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                line.push(choice_words(cards, &s, picks));
                if s.answer(picks).is_err() {
                    break;
                }
                step = next;
            }
            LineStep::Options { options, .. } => {
                for option in options.iter_mut() {
                    let at = line.len();
                    use super::line::OptionPlay;
                    if matches!(
                        option.play,
                        OptionPlay::Keep | OptionPlay::KeepAbility | OptionPlay::KeepAttach
                    ) {
                        line.push(format!("keep {}", print_name(cards, &option.print)));
                    }
                    walk(cards, &s, &mut option.line, line, out);
                    line.truncate(at);
                }
                break;
            }
            LineStep::Chance { outcomes, report, .. } => {
                let card = match report.0.take() {
                    Some(mut draw) => {
                        draw.line = line.clone();
                        let card = draw.card.clone();
                        out.push(*draw);
                        card
                    }
                    None => String::new(),
                };
                for branch in outcomes.iter_mut() {
                    let mut after = s.clone();
                    if after.call(branch.outcome.clone()).is_err() {
                        continue;
                    }
                    let Some(next) = &mut branch.next else {
                        continue;
                    };
                    let at = line.len();
                    let what = branch.group.as_deref().map_or_else(
                        || outcome_words(cards, &branch.outcome),
                        |g| group_words(cards, g),
                    );
                    let whose = if card.is_empty() {
                        "draw".to_string()
                    } else {
                        format!("{card}'s draw")
                    };
                    line.push(format!("{whose}: {what}"));
                    walk(cards, &after, next, line, out);
                    line.truncate(at);
                }
                break;
            }
            LineStep::End { .. } => break,
        }
    }
    line.truncate(depth);
}

fn name(s: &Session, id: Id) -> String {
    s.card(id).map_or_else(|| format!("#{id}"), |c| c.name.clone())
}

fn print_name(cards: &Cards, print: &str) -> String {
    cards
        .of_print(print)
        .map_or_else(|| print.to_string(), |c| c.name.clone())
}

fn command_words(s: &Session, command: &Command) -> String {
    match command {
        Command::PlayCard { card } => format!("play {}", name(s, *card)),
        Command::PlayBasic { card } => format!("bench {}", name(s, *card)),
        // Named by its top card: the Pokémon is its stack's bottom card (Dunsparce under
        // Dudunsparce).
        Command::UseAbility { pokemon } => {
            let top = s
                .state()
                .players
                .iter()
                .flat_map(|p| p.active.iter().chain(&p.bench))
                .find(|pk| pk.stack[0] == *pokemon)
                .and_then(|pk| pk.stack.last().copied())
                .unwrap_or(*pokemon);
            format!("use {}", name(s, top))
        }
        Command::AttachEnergy { card, onto } => format!("attach {} to {}", name(s, *card), name(s, *onto)),
        other => format!("{other:?}"),
    }
}

fn choice_words(cards: &Cards, s: &Session, picks: &[Pick]) -> String {
    if picks.is_empty() {
        return "choose nothing".to_string();
    }
    let words: Vec<String> = picks
        .iter()
        .map(|pick| match pick {
            Pick::Card(id) => name(s, *id),
            Pick::Print(print) => print_name(cards, print),
            other => format!("{other:?}"),
        })
        .collect();
    format!("choose {}", words.join(", "))
}

fn outcome_words(cards: &Cards, outcome: &Outcome) -> String {
    match outcome {
        Outcome::Cards(prints) => prints
            .iter()
            .map(|p| print_name(cards, p))
            .collect::<Vec<_>>()
            .join(", "),
        other => format!("{other:?}"),
    }
}

/// A draw group's name in words: "1 Riolu, 2 searches for Solrock".
pub(super) fn group_words(cards: &Cards, name: &[GroupCards]) -> String {
    if name.is_empty() {
        return "no out".to_string();
    }
    name.iter()
        .map(|c| {
            let mut names: Vec<String> = c.prints.iter().map(|p| print_name(cards, p)).collect();
            names.dedup();
            let what = names.join(if c.one_of { " or " } else { "/" });
            if c.search {
                format!("{} searches for {what}", c.count)
            } else {
                format!("{} {what}", c.count)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}
