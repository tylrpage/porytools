//! The line rules (M6a, `docs/solver.md`, "Line rules and draw groups"): the solver proposes
//! the plays toward the goal, and the engine plays and checks each step. This turn, for the
//! goals whose pieces are on the one model (`pieces.rs`; the In hand piece, and the In play,
//! Active, Energy and Nothing stops it pieces with their board rules, `board.rs`).
//!
//! These are the **getting rules** (`docs/solver.md`, "One model: goal parts declare
//! pieces"): they get the cards the ways left need into the hand, and read only those needs
//! (`Need`: which cards and how many), never the goal's parts. The goal itself is read only
//! where it is checked (`Search::holds`, rule 1 and a line's end) and bounded (`ceiling.rs`).

mod board;
mod piece_outs;
mod thin_costs;
mod way_facts;

use crate::card_data::Card;
use crate::cards::Script;
use crate::engine::{ChanceKind, ChoiceKind, Command, Effect, Outcome, Pause, Pick, Session};
use crate::game::action::Zone;
use crate::game::record::Node;
use crate::game::{Id, Print};
use crate::profile::profile;

use super::line::{
    ChanceBranch, ChanceStep, GroupCards, LineOption, NoWay, OptionPlay, OptionTarget, Others, Piece, Skip,
    Slot,
};
use super::outs::{OutKind, Outs, Required, hand_covers, outs_and_kinds, usable_in_play, usable_script};
use super::pieces::{self, Need};
use super::progress::Progress;
use super::reach::names;
use super::report::{
    Annex, DrawReport, GroupReport, GroupSource, LineRule, NotExact, SolverReport, TooBigReport, WidestDraw,
};
use super::thin::{BoardWays, ThinPlay, WaysLeft, draw_range, shuffle_then_draw};
use super::trace::{Scope, trace, trace_at, trace_step};
use super::{
    Attempt, CardGroup, Goal, GoalAnswer, Horizon, LineStep, LineTree, Opened, Question, Search, SolveError,
    open,
};
use crate::cards::{self, CardEffect};
use crate::engine::Trigger;
use crate::game::knowledge::after_deck_search;
use crate::game::queries::supporter_played_this_turn;

/// The question's answer by the line rules, giving up past `max_positions`.
pub fn attempt(q: &Question, max_positions: u64) -> Result<Attempt, SolveError> {
    Ok(attempt_traced(q, max_positions)?.0)
}

/// The site's call (`wasm::line_tree`): as `attempt`, a goal the line rules don't answer yet
/// as `Attempt::NotAnsweredYet`, another error as `Attempt::Failed` with the solver section where
/// it was raised (`report.rs`).
pub fn reported_attempt(q: &Question, max_positions: u64) -> Attempt {
    reported_attempt_with(q, max_positions, u64::MAX, None)
}

/// As `reported_attempt`, calling `on_share` with the share of the run finished (`progress.rs`)
/// every `every` positions when it has risen, and with 1 at the end of an answer. The share
/// changes nothing else: the same odds and positions.
pub fn reported_attempt_sharing(
    q: &Question,
    max_positions: u64,
    every: u64,
    on_share: &dyn Fn(f64),
) -> Attempt {
    reported_attempt_with(q, max_positions, u64::MAX, Some((on_share, every)))
}

/// As `reported_attempt_sharing`, also giving up (Too big) once the memory held passes
/// `max_memory` bytes (`crate::memory::held`; only on WASM, where the page runs it).
pub fn reported_attempt_within(
    q: &Question,
    max_positions: u64,
    max_memory: u64,
    every: u64,
    on_share: &dyn Fn(f64),
) -> Attempt {
    reported_attempt_with(q, max_positions, max_memory, Some((on_share, every)))
}

fn reported_attempt_with(
    q: &Question,
    max_positions: u64,
    max_memory: u64,
    on_share: Option<(&dyn Fn(f64), u64)>,
) -> Attempt {
    match attempt_reporting(q, max_positions, max_memory, on_share) {
        Ok((attempt, _)) => attempt,
        Err(Failure {
            error: SolveError::NotAnsweredYet,
            ..
        }) => Attempt::NotAnsweredYet,
        Err(failure) => Attempt::Failed {
            message: failure.error.to_string(),
            solver: *failure.solver,
        },
    }
}

/// The question's answer by the line rules, as `attempt`, and the session the line starts
/// from.
pub(super) fn attempt_traced<'a>(
    q: &Question<'a>,
    max_positions: u64,
) -> Result<(Attempt, Option<Session<'a>>), SolveError> {
    attempt_reporting(q, max_positions, u64::MAX, None).map_err(|f| f.error)
}

/// An error and the solver section where it was raised.
struct Failure {
    error: SolveError,
    solver: Box<SolverReport>,
}

impl From<SolveError> for Failure {
    fn from(error: SolveError) -> Self {
        Failure {
            error,
            solver: Box::default(),
        }
    }
}

fn attempt_reporting<'a>(
    q: &Question<'a>,
    max_positions: u64,
    max_memory: u64,
    on_share: Option<(&dyn Fn(f64), u64)>,
) -> Result<(Attempt, Option<Session<'a>>), Failure> {
    let attempt = |a: Attempt| Ok((a, None));
    // Not yet from the setup (the opening hand, the opponent's turn) or into the next turn.
    let of_pieces = way_facts::covers(q.goal);
    if q.horizon != Horizon::ThisTurn || !(pieces::alternatives(q.goal).is_some() || of_pieces) {
        return Err(SolveError::NotAnsweredYet.into());
    }
    let (mut search, s) = match open(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        max_positions,
    )? {
        Opened::AlreadyTrue => {
            return attempt(Attempt::Answer {
                answer: GoalAnswer::AlreadyTrue,
                positions: 0,
            });
        }
        Opened::Search(search, s) => (search, s),
    };
    search.thinning = q.thinning;
    // Goals of pieces (In play, Can attack, Energy attached): the line, the outs and the piece
    // with no way all from the loop's ways (`rules/piece_outs.rs`).
    let mut rules = Rules::new(&search, max_positions, on_share).with_board(&s);
    rules.max_memory = max_memory;
    let mut no_way = Vec::new();
    let mut piece_outs = None;
    let mut stopped = false;
    if of_pieces {
        match rules.piece_answer(&s) {
            Ok(found) => {
                piece_outs = Some(found.outs);
                no_way = found.no_way;
                stopped = found.stopped;
            }
            Err(SolveError::TooBig) => return attempt(rules.too_big()),
            Err(e) => return Err(e.into()),
        }
    }
    // An In hand part with no way left at all (M6b 22): its ceiling is 0, so no line reaches
    // it. A 0% the rules merely find names nothing.
    if no_way.is_empty() {
        no_way.extend(in_hand_no_way(&search, &s, q.goal, 0));
    }
    let best = if !no_way.is_empty() {
        Ok(LineStep::End { reached: false })
    } else {
        rules.best_line(&s)
    };
    let mut root = match best {
        Ok(root) => root,
        Err(SolveError::TooBig) => return attempt(rules.too_big()),
        Err(error) => {
            let solver = Box::new(rules.error_report(&error));
            return Err(Failure { error, solver });
        }
    };
    // Something stops X and nothing the rules found clears it: not a claim of no way.
    if stopped && root.odds() == 0.0 {
        return Err(SolveError::NotAnsweredYet.into());
    }
    rules.progress.finish();
    profile!(all "after the line (outs, report)");
    let outs = piece_outs.unwrap_or_else(|| search.outs(&s));
    let draws = super::report::take_draws(q.cards, &s, &mut root);
    let tree = LineTree {
        record: s.record().clone(),
        node: q.node,
        root,
    };
    let answer = Attempt::Answer {
        answer: GoalAnswer::Odds {
            odds: tree.root.odds(),
            tree: Box::new(tree),
            outs,
            not_considered: not_considered(q.cards, &s, search.player),
            skipped: rules.skips.take(),
            solver: SolverReport {
                draws,
                ..SolverReport::default()
            },
            no_way,
        },
        positions: rules.positions.get(),
    };
    Ok((answer, Some(s)))
}

/// The goal's first In hand part with no way left at all, when that makes the goal 0%
/// (`docs/solver.md`, "No way, for In hand"): every copy prized, or in the discard pile or
/// Lost Zone with nothing to take it back, or nothing left that brings one to the hand. That
/// is the part's ceiling being 0 (`ceiling.rs`): above every line, so no line reaches it.
/// `first` is the goal's first part's index (`NoWay::part`).
fn in_hand_no_way(search: &Search, s: &Session, goal: &Goal, first: u32) -> Option<NoWay> {
    match goal {
        Goal::InHand { cards, at_least } => {
            // Whether a card brings one to the hand is read only at the player's commands.
            let mine = matches!(s.pause(), Pause::Commands(p) if *p == search.player);
            (search.ceiling_for(goal, s, !mine) == Some(0.0)).then(|| NoWay {
                name: group_name(search, cards),
                part: first,
                piece: Piece::InHand { count: *at_least },
            })
        }
        Goal::And { parts } => indexed(parts, first)
            .into_iter()
            .find_map(|(part, i)| in_hand_no_way(search, s, part, i)),
        Goal::Or { parts } => {
            let each: Option<Vec<NoWay>> = indexed(parts, first)
                .into_iter()
                .map(|(part, i)| in_hand_no_way(search, s, part, i))
                .collect();
            each?.into_iter().next()
        }
        _ => None,
    }
}

/// Each of the parts with its first part's index (`NoWay::part`), the first starting at `first`.
fn indexed(parts: &[Goal], first: u32) -> Vec<(&Goal, u32)> {
    let mut at = first;
    parts
        .iter()
        .map(|part| {
            let i = at;
            at += part.part_count();
            (part, i)
        })
        .collect()
}

/// The names of a group's cards, "Riolu or Solrock".
fn group_name(search: &Search, group: &CardGroup) -> String {
    let mut names: Vec<String> = Vec::new();
    let of_prints = group
        .prints
        .iter()
        .filter_map(|p| search.cards.of_print(p).map(|c| c.name.clone()));
    for name in of_prints.chain(group.names.iter().cloned()) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names.join(" or ")
}

struct Rules<'r, 'c> {
    search: &'r Search<'c>,
    max_positions: u64,
    /// The memory the run may hold, in bytes (`crate::memory::held`; WASM only): past it the
    /// run is Too big, before the browser runs out.
    max_memory: u64,
    /// The memory cap, not the positions, made it Too big.
    over_memory: std::cell::Cell<bool>,
    /// The share of the run finished, for the page's estimated time left.
    progress: Progress<'r>,
    /// For a goal with pieces on the board (M6b 16, 17): its alternatives with the ways spread
    /// out, and the cards the ways read (`board.rs`). `None`: the goal's alternatives are its
    /// `or`s.
    board: Option<Board<'c>>,
    /// The Benched Pokémon a switch out of X takes (`board.rs`), until its choice is answered.
    switch_out_to: std::cell::Cell<Option<Id>>,
    positions: std::cell::Cell<u64>,
    /// The goal part rule 2 chose the last search for: its search takes that part's cards
    /// first.
    target: std::cell::RefCell<Option<CardGroup>>,
    /// The requirement a search was played for (#122, `requirement_play`): its search choice
    /// takes a card of it.
    requirement: std::cell::RefCell<Option<CardGroup>>,
    /// Whether the choices being answered are a search's played before a shuffle (rule 3).
    before_shuffle: std::cell::Cell<bool>,
    /// Whether the choices being answered are a drawing Ability's cost (rule 5): it may
    /// discard the card it needs.
    paying_for_a_draw: std::cell::Cell<bool>,
    /// Whether the choices being answered are a search played to thin the deck before a
    /// drawing Ability (rule 5).
    thinning: std::cell::Cell<bool>,
    /// How many draws the line being worked out has had.
    draws_deep: std::cell::Cell<u32>,
    /// The prints each draw the line is inside counted as harmless, outermost first.
    harmless: std::cell::RefCell<Vec<Vec<Print>>>,
    /// Which of the goal's alternatives the line being worked out is toward.
    alternative: std::cell::Cell<usize>,
    /// The values of the draws worked out, by `draw_key` (M6a 11).
    draws: std::cell::RefCell<std::collections::HashMap<super::key::Key, f64>>,
    /// The odds of rule 2's line alone from the positions it was worked out from
    /// (`searches_line`).
    searches: std::cell::RefCell<std::collections::HashMap<super::key::Key, f64>>,
    /// What was worked out at the sessions of the decisions being worked out, while each is
    /// borrowed (`keeping`).
    kept_at: std::cell::RefCell<Vec<Kept>>,
    /// The lines dropped so far because the engine refused a step (ADR 0007), deduplicated.
    skips: std::cell::RefCell<Vec<Skip>>,
    /// The rule behind the last decision `decide` returned, for the report (`report.rs`).
    rule: std::cell::Cell<LineRule>,
    /// How many lines (`line`) the one being worked out is inside.
    depth: std::cell::Cell<u32>,
    /// For each draw group being worked out, innermost last: the depth of its line and the
    /// rules its decisions came from.
    group_rules: std::cell::RefCell<Vec<(u32, Vec<LineRule>)>>,
    /// The card a line starts in the middle of (its play just made by `after`), for the
    /// line's errors and draws; taken by the next `line`.
    played: std::cell::RefCell<String>,
    /// Each error raised in a line, once, with the harmless stack where it was raised.
    raised: std::cell::RefCell<Vec<(SolveError, Vec<Vec<Print>>)>>,
    /// The widest draw built so far, for a Too big answer.
    widest: std::cell::RefCell<Option<WidestDraw>>,
    /// How many draws had their groups played.
    draws_played: std::cell::Cell<u32>,
}

/// A goal with pieces on the board, on the loop (`board.rs`).
struct Board<'c> {
    cards: board::WayCards,
    alternatives: Vec<board::Alternative<'c>>,
}

impl<'r, 'c> Rules<'r, 'c> {
    /// The rules for a goal with pieces on the board, from the session the line starts at (the
    /// decklist's cards the ways read).
    fn with_board(mut self, s: &Session) -> Self {
        let decklist = s.record().start.players[self.search.player as usize]
            .deck
            .contents
            .clone()
            .unwrap_or_default();
        let cards = board::WayCards::of(self.search.cards, &decklist);
        if let Some(alternatives) =
            board::alternatives(self.search.goal, 0, &cards, self.search.cards, &decklist)
            && alternatives
                .iter()
                .any(|a| !a.wanted.is_empty() || a.stadium.is_some())
        {
            self.board = Some(Board { cards, alternatives });
        }
        self
    }

    /// The goal's alternatives, each what its In hand pieces need: its `or`s spread out, and
    /// with pieces on the board each of their ways (`board.rs`).
    fn alternatives(&self) -> Vec<Vec<Need<'c>>> {
        match &self.board {
            Some(board) => board.alternatives.iter().map(|a| a.hand.clone()).collect(),
            None => alternatives(self.search.goal),
        }
    }

    fn new(search: &'r Search<'c>, max_positions: u64, on_share: Option<(&'r dyn Fn(f64), u64)>) -> Self {
        Rules {
            search,
            max_positions,
            max_memory: u64::MAX,
            over_memory: std::cell::Cell::new(false),
            progress: Progress::new(on_share),
            board: None,
            switch_out_to: std::cell::Cell::new(None),
            positions: std::cell::Cell::new(0),
            target: std::cell::RefCell::new(None),
            requirement: std::cell::RefCell::new(None),
            before_shuffle: std::cell::Cell::new(false),
            paying_for_a_draw: std::cell::Cell::new(false),
            thinning: std::cell::Cell::new(false),
            draws_deep: std::cell::Cell::new(0),
            harmless: std::cell::RefCell::new(Vec::new()),
            alternative: std::cell::Cell::new(0),
            draws: std::cell::RefCell::new(std::collections::HashMap::new()),
            searches: std::cell::RefCell::new(std::collections::HashMap::new()),
            kept_at: std::cell::RefCell::new(Vec::new()),
            skips: std::cell::RefCell::new(Vec::new()),
            rule: std::cell::Cell::new(LineRule::NoPlay),
            depth: std::cell::Cell::new(0),
            group_rules: std::cell::RefCell::new(Vec::new()),
            played: std::cell::RefCell::new(String::new()),
            raised: std::cell::RefCell::new(Vec::new()),
            widest: std::cell::RefCell::new(None),
            draws_played: std::cell::Cell::new(0),
        }
    }

    /// Records an error raised in a line with the harmless stack where it was raised, once.
    fn raised(&self, e: SolveError) -> SolveError {
        let mut raised = self.raised.borrow_mut();
        if !raised.iter().any(|(r, _)| *r == e) {
            raised.push((e.clone(), self.harmless.borrow().clone()));
        }
        e
    }

    /// The solver section of an error the rules returned: the harmless stack where it was
    /// raised, and a `NotExact`'s card and draw.
    fn error_report(&self, e: &SolveError) -> SolverReport {
        let harmless = self
            .raised
            .borrow()
            .iter()
            .find(|(r, _)| r == e)
            .map(|(_, stack)| stack.clone())
            .unwrap_or_default();
        let not_exact = match e {
            SolveError::NotExact { card, draw } => Some(NotExact {
                card: card.clone(),
                draw: draw.clone(),
            }),
            _ => None,
        };
        SolverReport {
            draws: Vec::new(),
            harmless,
            not_exact,
            too_big: None,
        }
    }

    /// A Too big answer, naming the widest draw built and how far the rules got.
    fn too_big(&self) -> Attempt {
        Attempt::TooBig {
            solver: SolverReport {
                too_big: Some(TooBigReport {
                    widest: self.widest.borrow().clone(),
                    draws: self.draws_played.get(),
                    positions: self.positions.get(),
                    memory: self.over_memory.get(),
                }),
                ..SolverReport::default()
            },
        }
    }

    /// Notes a draw built with `groups` groups that can happen, the widest so far if it is.
    fn note_draw(&self, card: &str, drawn: u32, groups: u64) {
        let mut widest = self.widest.borrow_mut();
        if widest.as_ref().is_none_or(|w| groups > w.groups) {
            *widest = Some(WidestDraw {
                card: card.to_string(),
                drawn,
                groups,
            });
        }
    }

    /// The decision, noting the rule behind it.
    fn by(&self, rule: LineRule, decision: Decision) -> Decision {
        self.rule.set(rule);
        decision
    }

    /// Notes a rule behind a decision of the line being worked out, when it is a draw group's
    /// own line.
    fn note(&self, rule: LineRule) {
        if let Some((depth, rules)) = self.group_rules.borrow_mut().last_mut()
            && *depth == self.depth.get()
        {
            rules.push(rule);
        }
    }
}

/// One line deeper (`Rules::depth`) until it is dropped.
struct Deeper<'a>(&'a std::cell::Cell<u32>);

impl<'a> Deeper<'a> {
    fn new(depth: &'a std::cell::Cell<u32>) -> Self {
        depth.set(depth.get() + 1);
        Deeper(depth)
    }
}

impl Drop for Deeper<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}

/// The rules' line from the end of the question's record, after `first` is played, when the
/// decision there has exactly `options` (the goal's first alternative; `playing`: the card
/// whose choice it is), and the skips (tests: a refused option without having to find a rule
/// that proposes one).
#[cfg(test)]
pub(super) fn options_line(
    q: &Question,
    first: Command,
    playing: &str,
    options: Vec<Step>,
) -> (Result<LineStep, SolveError>, Vec<Skip>) {
    let Ok(Opened::Search(search, mut s)) = open(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        u64::MAX,
    ) else {
        panic!("no search at the node");
    };
    s.submit(first).expect("the first command plays");
    let rules = Rules::new(&search, u64::MAX, None).with_board(&s);
    let alternatives = rules.alternatives();
    let line = rules
        .best_option(&s, &alternatives[0], &[], playing, options.into_iter())
        .map(|decision| match decision {
            Decision::Line(line) => line,
            Decision::Play(_) | Decision::End => panic!("a line from the options"),
        });
    (line, rules.skips.take())
}

/// What `Rules::keeping` keeps for a session, by its address.
struct Kept {
    at: usize,
    outs: Option<(Outs, Vec<(Print, OutKind)>)>,
    legal: Option<Vec<Command>>,
}

/// What a line may play at the player's decisions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Rule 2 only: searches, no shuffle-and-draw Supporter.
    Searches,
    /// Every rule.
    Any,
}

/// The rules' choice at a decision: play a command, end, or a line worked out from here.
enum Decision {
    Play(Command),
    End,
    Line(LineStep),
}

/// A step of a line: a command, or the answer to the choice the engine asks.
#[derive(Clone)]
pub(super) enum Step {
    Command(Command),
    Choice(Vec<Pick>),
}

/// A step of the line as played, and the record nodes it finished.
pub(super) type Played = (Step, Vec<Node>);

/// Plays a step of the line, `card` being the card it plays or whose choice it answers.
/// Returns the record nodes it finished. A step the engine refuses is `SolveError::Refused`
/// naming the card and the step: the line is dropped where it meets another option, the goal's
/// other alternatives or the other groups of a draw (`Rules::drop_refused`, ADR 0007).
pub(super) fn play_step(s: &mut Session, step: &Step, card: &str) -> Result<Vec<Node>, SolveError> {
    let written = s.record().nodes.len();
    let (done, words) = match step {
        Step::Command(command) => {
            let words = match command {
                Command::PlayCard { .. } => "play it".to_string(),
                Command::PlayBasic { .. } => "bench it".to_string(),
                Command::UseAbility { .. } => "use its Ability".to_string(),
                other => format!("{other:?}"),
            };
            (s.submit(command.clone()), words)
        }
        Step::Choice(picks) => {
            let words = match s.pause() {
                Pause::Choice(choice) => choice_words(choice.kind),
                _ => "a choice".to_string(),
            };
            (s.answer(picks), words)
        }
    };
    if let Err(reason) = done {
        trace_at!("refused: {card}, {words} ({reason:?})");
        return Err(SolveError::Refused {
            card: card.to_string(),
            step: words,
            reason: format!("{reason:?}"),
        });
    }
    trace_step!("{card}: {words}");
    Ok(s.record().nodes[written..].to_vec())
}

/// A choice in words, as a step of the card that asks it ("its discard").
fn choice_words(kind: ChoiceKind) -> String {
    match kind {
        ChoiceKind::Discard => "its discard".into(),
        ChoiceKind::Search => "its search".into(),
        ChoiceKind::May => "whether to use its Ability".into(),
        ChoiceKind::InPlay => "the Pokémon it goes onto".into(),
        ChoiceKind::Mode => "its mode".into(),
        other => format!("its {other:?} choice"),
    }
}

/// The card a command plays or uses.
fn command_card(command: &Command) -> Option<Id> {
    match command {
        Command::PlayCard { card } | Command::PlayBasic { card } | Command::AttachEnergy { card, .. } => {
            Some(*card)
        }
        Command::UseAbility { pokemon } => Some(*pokemon),
        _ => None,
    }
}

impl Rules<'_, '_> {
    /// The best line the rules find: the goal's alternatives (its `or`s) tried in turn, the
    /// one with the best odds kept (the first of equals).
    fn best_line(&self, s: &Session) -> Result<LineStep, SolveError> {
        let alternatives = self.alternatives();
        let mut best: Option<(usize, LineStep)> = None;
        let mut refused = None;
        let split = self.progress.split(alternatives.len());
        for (i, needs) in alternatives.iter().enumerate() {
            let _part = split.part(i);
            self.alternative.set(i);
            let _scope = Scope::new();
            trace_step!("alternative {i}");
            trace!("alternative {i}");
            let line = match self.line(s, needs, Mode::Any, &[]) {
                Ok(line) => line,
                Err(e) => {
                    self.drop_refused(e, &mut refused)?;
                    continue;
                }
            };
            if best.as_ref().is_none_or(|(_, b)| line.odds() > b.odds()) {
                best = Some((i, line));
            }
        }
        // Every line refused at the root: 0% would be a false answer.
        if let (None, Some(e)) = (&best, refused) {
            trace!("every line refused at the root: {e}");
            return Err(e);
        }
        let Some((i, mut line)) = best.filter(|(_, line)| line.odds() > 0.0) else {
            return Ok(LineStep::End { reached: false });
        };
        self.alternative.set(i);
        profile!(all "the kept line's stored branches (expand)");
        self.expand(s, &alternatives[i], &mut line)?;
        Ok(line)
    }

    /// A draw group's line (`run`, toward the alternative whose needs it is given): with an
    /// `or` goal the group chooses again among every alternative, whichever the draw made
    /// easier, the best kept (the first of equals, in the goal's order, so a branch stored
    /// without its line chooses the same when `expand` works it out). The draw groups keep
    /// apart what every alternative reads (`pieces::Needs`), so this reads nothing they
    /// didn't (`docs/solver.md`, "One model", "Exactness"). Otherwise the line toward `needs`.
    fn chosen_again<T>(
        &self,
        needs: &[Need],
        run: impl Fn(&[Need]) -> Result<T, SolveError>,
        odds: impl Fn(&T) -> f64,
    ) -> Result<T, SolveError> {
        let alternatives = self.alternatives();
        if alternatives.len() <= 1 {
            return run(needs);
        }
        let outer = self.alternative.get();
        let mut best: Option<T> = None;
        let mut refused = None;
        let mut failed = None;
        let split = self.progress.split(alternatives.len());
        for (i, needs) in alternatives.iter().enumerate() {
            let _part = split.part(i);
            self.alternative.set(i);
            trace!("group: alternative {i}");
            match run(needs) {
                Ok(line) => {
                    if best.as_ref().is_none_or(|b| odds(&line) > odds(b)) {
                        best = Some(line);
                    }
                }
                Err(e) => {
                    if let Err(e) = self.drop_refused(e, &mut refused) {
                        failed = Some(e);
                        break;
                    }
                }
            }
        }
        self.alternative.set(outer);
        if let Some(e) = failed {
            return Err(e);
        }
        match (best, refused) {
            (Some(line), _) => Ok(line),
            (None, Some(e)) => Err(e),
            (None, None) => Err(SolveError::NotALine),
        }
    }

    /// Works out the lines of the branches stored without one (a draw answered from the table
    /// of draw values, `groups_of`), `s` being the session the step starts from. Each is the
    /// rules' line from the branch's position, as `groups_of` works it out: the table is only
    /// read where the rules' choices don't depend on the play that led there (`draw`).
    fn expand(&self, s: &Session, needs: &[Need], step: &mut LineStep) -> Result<(), SolveError> {
        let refused = |_| SolveError::NotALine;
        match step {
            LineStep::Command { command, next, .. } => {
                let mut after = s.clone();
                after.submit(command.clone()).map_err(refused)?;
                self.expand(&after, needs, next)
            }
            LineStep::Choice { picks, next, .. } => {
                let mut after = s.clone();
                after.answer(picks).map_err(refused)?;
                self.expand(&after, needs, next)
            }
            LineStep::Options { options, .. } => {
                for option in options {
                    self.expand(s, needs, &mut option.line)?;
                }
                Ok(())
            }
            LineStep::Chance { outcomes, .. } => {
                for branch in outcomes {
                    let mut after = s.clone();
                    after.call(branch.outcome.clone()).map_err(refused)?;
                    if let Some(next) = &mut branch.next {
                        self.expand(&after, needs, next)?;
                        continue;
                    }
                    let line = self.chosen_again(
                        needs,
                        |needs| {
                            *self.target.borrow_mut() = None;
                            self.before_shuffle.set(false);
                            self.paying_for_a_draw.set(false);
                            self.thinning.set(false);
                            let mut line = self.line(&after, needs, Mode::Any, &[])?;
                            self.expand(&after, needs, &mut line)?;
                            Ok(line)
                        },
                        LineStep::odds,
                    )?;
                    branch.next = Some(Box::new(line));
                }
                Ok(())
            }
            LineStep::End { .. } => Ok(()),
        }
    }

    /// The line toward one alternative from `start`, `needs` being what its ways left need:
    /// its steps up to the goal's check, or up to a draw, which splits into its draw groups
    /// with the rules applied again in each.
    /// `kept`: searches the line keeps for the shuffle (rule 3).
    fn line(&self, start: &Session, needs: &[Need], mode: Mode, kept: &[Id]) -> Result<LineStep, SolveError> {
        profile!("rules: line loop");
        let _scope = Scope::new();
        let _deeper = Deeper::new(&self.depth);
        let player = self.search.player;
        let mut s = start.clone();
        let mut steps = Vec::new();
        // The card whose play the choices belong to, for errors.
        let mut playing = std::mem::take(&mut *self.played.borrow_mut());
        let end = loop {
            self.count()?;
            let step = match s.pause().clone() {
                Pause::Commands(p) if p == player => {
                    // Rule 1: the goal holds, end the turn.
                    if self.search.holds(&s) {
                        self.note(LineRule::GoalHolds);
                        break LineStep::End { reached: true };
                    }
                    self.before_shuffle.set(false);
                    self.thinning.set(false);
                    let now = self.needs_now(&s, needs);
                    let decision = self.keeping(&s, || self.decide(&s, &now, mode, kept))?;
                    self.note(match decision {
                        Decision::End => LineRule::NoPlay,
                        _ => self.rule.get(),
                    });
                    let command = match decision {
                        Decision::Play(command) => command,
                        Decision::End => break LineStep::End { reached: false },
                        Decision::Line(line) => break line,
                    };
                    playing = self.name_of(&s, &command);
                    self.paying_for_a_draw.set(self.draws_by_ability(&s, &command));
                    Step::Command(command)
                }
                Pause::Choice(choice) if choice.player == player => {
                    // What an accelerator attaches, and onto which wanted Pokémon: each an option.
                    if let Some(options) = self.accelerator_options(&s, &choice, &playing) {
                        self.note(LineRule::BoardPlay);
                        let now = self.needs_now(&s, needs);
                        let options = options.into_iter().map(Step::Choice);
                        match self.best_option(&s, &now, kept, &playing, options)? {
                            Decision::Line(line) => break line,
                            _ => break LineStep::End { reached: false },
                        }
                    }
                    if let Some(picks) = self.board_answer(&s, &choice, &playing) {
                        let step = Step::Choice(picks);
                        let nodes = play_step(&mut s, &step, &playing).map_err(|e| self.raised(e))?;
                        steps.push((step, nodes));
                        continue;
                    }
                    let now = self.needs_now(&s, needs);
                    let needs = &now[..];
                    let picks = self.keeping(&s, || self.answer(&s, &choice, needs));
                    let mut options = self.supporter_options(&s, &choice, &picks);
                    let mut rule = LineRule::SupporterPick;
                    if options.len() <= 1 && mode == Mode::Any {
                        options = self.keeping(&s, || self.out_options(&s, &choice, &picks));
                        rule = LineRule::OutPick;
                    }
                    let mut options: Vec<Step> =
                        options.into_iter().map(|pick| Step::Choice(vec![pick])).collect();
                    if self.takes_nothing(&s, &choice, &picks, needs) {
                        if options.len() <= 1 {
                            rule = LineRule::TakeNothing;
                        }
                        if options.is_empty() {
                            options.push(Step::Choice(picks.clone()));
                        }
                        options.push(Step::Choice(Vec::new()));
                    }
                    if options.len() > 1 {
                        self.note(rule);
                        match self.best_option(&s, needs, kept, &playing, options.into_iter())? {
                            Decision::Line(line) => break line,
                            _ => break LineStep::End { reached: false },
                        }
                    }
                    Step::Choice(picks)
                }
                // A draw that comes once the goal holds isn't shown: the line ends at the play
                // (Enriching Energy attached last, `docs/solver.md`, "Draws").
                Pause::Chance(_) if self.goal_holds_whatever_is_drawn(&s) => {
                    self.note(LineRule::GoalHolds);
                    break LineStep::End { reached: true };
                }
                Pause::Chance(chance) => break self.draw(&s, &chance, needs, &playing)?,
                // An engine stop in the middle of a line (an effect reaching into an empty
                // unknown deck) drops the line as a refusal does (ADR 0007).
                Pause::Stopped(e) => {
                    trace_at!("engine stopped: {playing}, its effect ({e:?})");
                    return Err(self.raised(SolveError::Refused {
                        card: playing,
                        step: "its effect".into(),
                        reason: format!("the engine stopped: {e:?}"),
                    }));
                }
                // The game is over (Run Away Draw used by the Active with an empty Bench): lost,
                // whatever the hand holds.
                Pause::Ended => break LineStep::End { reached: false },
                _ => {
                    break LineStep::End {
                        reached: self.search.holds(&s),
                    };
                }
            };
            let nodes = play_step(&mut s, &step, &playing).map_err(|e| self.raised(e))?;
            steps.push((step, nodes));
        };
        Ok(chain(steps, end))
    }

    /// At a chance, whether the goal holds already and nothing after it can undo that: the
    /// chance deals cards (a draw) and no card effect is left to run in the action. Cards
    /// coming into the hand undo no goal.
    fn goal_holds_whatever_is_drawn(&self, s: &Session) -> bool {
        let Pause::Chance(chance) = s.pause() else {
            return false;
        };
        matches!(chance.kind, ChanceKind::Cards { .. })
            && s.effects_ahead().next().is_none()
            && self.search.holds(s)
    }

    /// Whether taking nothing at this search is one more option (`OptionPlay::TakeNothing`,
    /// `docs/solver.md`, "Taking nothing"), a getting rule for every piece: the search is for a
    /// kind of card (it may take none; a search for "any card" must take one while the deck has
    /// cards, owner 2026-12-07), the rules' answer takes some, and nothing it can find is needed
    /// by the ways left or usable this turn (`useful_finds`), or the deck is short (`deck_short`).
    /// By what the search finds, never by card name.
    fn takes_nothing(
        &self,
        s: &Session,
        choice: &crate::engine::Choice,
        picks: &[Pick],
        needs: &[Need],
    ) -> bool {
        profile!("rules: takes_nothing");
        if choice.kind != ChoiceKind::Search || choice.min > 0 || picks.is_empty() {
            return false;
        }
        if self.deck_short(s, picks) {
            return true;
        }
        let useful = self.useful_finds(s, needs);
        !choice.options.iter().any(|option| match option {
            Pick::Print(print) => self
                .search
                .cards
                .of_print(print)
                .is_none_or(|card| useful(print, card)),
            _ => true,
        })
    }

    /// Whether the deck holds fewer cards than this part's picks and the later searches of the
    /// same deck could take, so what this part takes, a later one can't (`docs/solver.md`,
    /// "Searches sharing a deck"; owner, 2026-12-07).
    fn deck_short(&self, s: &Session, picks: &[Pick]) -> bool {
        let player = self.search.player;
        let left = s.state().players[player as usize].deck.count;
        // The first effect ahead is this part's own search.
        let later: u32 = s
            .effects_ahead()
            .skip(1)
            .filter_map(|e| match e {
                Effect::Search {
                    from: Zone::Deck,
                    count,
                    ..
                } => Some(count.max),
                _ => None,
            })
            .sum();
        later > 0 && left < picks.len() as u32 + later
    }

    /// The name of the card a command plays or uses, for errors.
    fn name_of(&self, s: &Session, command: &Command) -> String {
        profile!("rules: name_of");
        command_card(command)
            .and_then(|id| s.card(id))
            .map_or_else(String::new, |card| card.name.clone())
    }

    /// The rules at one of the player's decisions, the goal not holding. With a
    /// shuffle-and-draw Supporter to play: the searches' line when it reaches the goal (rule
    /// 2), else every harmless play first, then each search in the hand played first or kept,
    /// the better kept (rule 3), then the Supporter (rule 4). Otherwise rule 2.
    fn decide(&self, s: &Session, needs: &[Need], mode: Mode, kept: &[Id]) -> Result<Decision, SolveError> {
        profile!("rules: decide (board rules)");
        // The board rules first: a play toward a piece is never held back, but for one that
        // takes away what another part counts.
        match self.board_play(s, needs, kept)? {
            Some(board::BoardPlay::Decided(decision)) => {
                return Ok(self.by(LineRule::BoardPlay, decision));
            }
            Some(board::BoardPlay::OrHold(commands)) => {
                return Ok(self.by(
                    LineRule::BoardPlay,
                    self.or_hold(s, needs, mode, kept, commands, None)?,
                ));
            }
            None => {}
        }
        // A requirement of a way not spent, met by a play (#122): its Basic benched from the
        // hand at once; a search for it valued against holding it.
        if mode == Mode::Any {
            match self.requirement_play(s, needs, kept) {
                Some(RequirementPlay::Bench(command)) => {
                    return Ok(self.by(LineRule::Requirement, Decision::Play(command)));
                }
                Some(RequirementPlay::Search(command, group)) => {
                    return Ok(self.by(
                        LineRule::Requirement,
                        self.or_hold(s, needs, mode, kept, vec![command], Some(group))?,
                    ));
                }
                None => {}
            }
        }
        self.getting(s, needs, mode, kept)
    }

    /// The play that meets a requirement of a way not spent (#122, `docs/solver.md`, "Outs",
    /// "A requirement of a way"): a name a way in play or in the hand requires in play while no
    /// Pokémon of it is, as a missing In play piece of its own, with an In play piece's ways:
    /// a Basic of that name benched from the hand, else a search in the hand that finds one.
    /// Only while the goal is still short of a card, and never:
    /// - for a way whose cost takes only cards the goal is missing (it can never help: paying
    ///   it takes the card it would draw for);
    /// - a Bench spot a way to the goal could want after a draw (`Thin::room_for`), or a card
    ///   the goal names (its piece's, the board rules');
    /// - a Basic whose play isn't known (`thin::known`), or one the line keeps for the shuffle.
    fn requirement_play(&self, s: &Session, needs: &[Need], kept: &[Id]) -> Option<RequirementPlay> {
        profile!("rules: requirement_play");
        let missing = self.missing(s, needs);
        if missing.is_empty() {
            return None;
        }
        let cards = self.search.cards;
        let state = s.state();
        let player = self.search.player;
        let decklist = s.record().start.players[player as usize].deck.contents.as_ref()?;
        let helps = |filters: &[&crate::engine::Filter]| {
            filters.iter().all(|f| {
                decklist.iter().any(|(print, _)| {
                    cards
                        .of_print(print)
                        .is_some_and(|c| f.passes(c) && !missing.iter().any(|g| names(g, print, c)))
                })
            })
        };
        let mut wanted: Vec<&str> = Vec::new();
        for (name, filters) in super::outs::named_requirements(cards, state, player, decklist) {
            if !wanted.contains(&name) && helps(&filters) {
                wanted.push(name);
            }
        }
        if wanted.is_empty() {
            return None;
        }
        let hand = &state.players[player as usize].hand;
        let legal = self.legal(s);
        let required = self.search.required(s);
        let spots = if self.board.is_some() {
            self.spots_wanted(s)
        } else {
            0
        };
        let me = &state.players[player as usize];
        let room = |name: &str| match &self.search.free_thins {
            Some(thin) => thin.room_for(cards, state, player, &required, spots, name),
            None => me.bench.len() + 1 + spots <= crate::game::queries::bench_limit(state, player),
        };
        for name in wanted {
            let copies: Vec<(Id, &str, &Card)> = hand
                .iter()
                .filter_map(|&id| {
                    let print = state.print_of(id)?;
                    let card = cards.of_print(print)?;
                    (card.name == name && card.is_basic_pokemon()).then_some((id, print, card))
                })
                .collect();
            if !copies.is_empty() {
                let bench = copies.iter().find(|(id, print, card)| {
                    !kept.contains(id)
                        && legal.contains(&Command::PlayBasic { card: *id })
                        && super::thin::known(card)
                        && !self.search.needs.names(print, card)
                        && room(name)
                });
                if let Some((id, _, _)) = bench {
                    return Some(RequirementPlay::Bench(Command::PlayBasic { card: *id }));
                }
                continue;
            }
            let basic = |c: &Card| c.name == name && c.is_basic_pokemon() && super::thin::known(c);
            if !room(name) {
                continue;
            }
            let group = CardGroup {
                names: vec![name.to_string()],
                prints: Vec::new(),
            };
            let pools = self.pools(s);
            let search = self
                .searches(s)
                .into_iter()
                .filter(|h| command_card(&h.command).is_none_or(|card| !kept.contains(&card)))
                .filter(|h| pools.finds(&h.effects, &|_, c| basic(c)))
                .filter(|h| self.has_room(s, needs, h, None))
                .min_by(|a, b| a.preference.cmp(&b.preference));
            if let Some(h) = search {
                return Some(RequirementPlay::Search(h.command, group));
            }
        }
        None
    }

    /// Each board play an option, valued, and holding them: the line of the getting rules'
    /// decision without them, its own options beside the plays (`docs/solver.md`, "A play that
    /// takes away what another part counts"). At the next decision the board rules apply again.
    fn or_hold(
        &self,
        s: &Session,
        needs: &[Need],
        mode: Mode,
        kept: &[Id],
        commands: Vec<Command>,
        requirement: Option<CardGroup>,
    ) -> Result<Decision, SolveError> {
        let target = self.target.borrow().clone();
        let flags = (
            self.before_shuffle.get(),
            self.paying_for_a_draw.get(),
            self.thinning.get(),
        );
        let restore = || {
            *self.target.borrow_mut() = target.clone();
            self.before_shuffle.set(flags.0);
            self.paying_for_a_draw.set(flags.1);
            self.thinning.set(flags.2);
        };
        let mut lines = Vec::new();
        let split = self.progress.split(commands.len() + 1);
        let n = commands.len();
        for (i, command) in commands.into_iter().enumerate() {
            let _part = split.part(i);
            restore();
            *self.requirement.borrow_mut() = requirement.clone();
            let step = Step::Command(command);
            let (play, print) = self.option_of(s, &step);
            let line = self.after(s, needs, kept, "", step);
            *self.requirement.borrow_mut() = None;
            lines.push((play, print, line));
        }
        let mut lines = self.not_refused(lines)?;
        restore();
        let held_part = split.part(n);
        let held = match self.getting(s, needs, mode, kept) {
            Ok(Decision::Play(command)) => self.after(s, needs, kept, "", Step::Command(command)).map(Some),
            Ok(Decision::Line(line)) => Ok(Some(line)),
            Ok(Decision::End) => Ok(None),
            Err(e) => Err(e),
        };
        drop(held_part);
        drop(split);
        match held {
            Ok(Some(LineStep::Options { options, .. })) => {
                lines.extend(options.into_iter().map(|o| (o.play, o.print, *o.line)));
            }
            Ok(Some(line)) => {
                let (play, print) = self.first_play(s, &line);
                lines.push((play, print, line));
            }
            Ok(None) => {}
            Err(e) => self.drop_refused(e, &mut None)?,
        }
        Ok(if lines.is_empty() {
            Decision::End
        } else {
            Decision::Line(one_or_options(s, lines))
        })
    }

    /// The getting rules at one of the player's decisions, after the board rules: `decide`'s
    /// rest.
    fn getting(&self, s: &Session, needs: &[Need], mode: Mode, kept: &[Id]) -> Result<Decision, SolveError> {
        profile!("rules: getting rules");
        let rule_2 = |s: &Session| match self.next_play(s, needs) {
            Some((rule, command)) => self.by(rule, Decision::Play(command)),
            None => Decision::End,
        };
        if mode == Mode::Searches {
            return Ok(rule_2(s));
        }
        let supporters = self.shuffle_and_draw(s);
        // Two things tried in turn, for the share finished: the searches' line in the first
        // half of the part, the rest of the decision (and the plays after it) in the second.
        let searches_half = self.progress.first_half();
        // A refused searches' line is dropped: as one reaching nothing, it's never taken.
        let searches = match self.searches_line(s, needs) {
            Ok(line) => line,
            Err(e) => {
                self.drop_refused(e, &mut None)?;
                LineStep::End { reached: false }
            }
        };
        drop(searches_half);
        // The searches' line taken when no line can do better: it reaches the goal for sure,
        // or as often as the ceiling (`ceiling.rs`), above every line, says it can be met at
        // all (before the first deck search: Fighting Gong when not every Riolu is prized).
        let ceiling = || self.search.ceiling_of(s, false).unwrap_or(1.0);
        if searches.odds() == 1.0 || (searches.odds() > 0.0 && searches.odds() >= ceiling() - 1e-9) {
            return Ok(self.by(LineRule::SearchesLine, Decision::Line(searches)));
        }
        if supporters.is_empty() {
            if let Some(command) = self.search_for_a_draw(s, needs) {
                return Ok(self.by(LineRule::SearchForADraw, Decision::Play(command)));
            }
            // Rule 5: each drawing Ability usable now is an option; rule 2's search before it
            // by the order rules (`search_or_draw`), else as one more option.
            let abilities = self.drawing_abilities(s, needs);
            if abilities.is_empty() {
                // Rule 2: a missing goal card first, else each search for a kind of out.
                if let Some(command) = self.goal_search(s, needs) {
                    return Ok(self.by(LineRule::GoalSearch, Decision::Play(command)));
                }
                let options = self.out_searches(s, needs).into_iter().map(Step::Command);
                return Ok(self.by(
                    LineRule::OutSearch,
                    self.best_option(s, needs, kept, "", options)?,
                ));
            }
            let first = match self.search_or_draw(s, needs) {
                Order::SearchFirst(command) => {
                    return Ok(self.by(LineRule::SearchBeforeTheDraw, Decision::Play(command)));
                }
                Order::DrawFirst => Vec::new(),
                Order::Both(commands) => commands,
            };
            let options = first.into_iter().chain(abilities).map(Step::Command);
            return Ok(self.by(
                LineRule::DrawingAbility,
                self.best_option(s, needs, kept, "", options)?,
            ));
        }
        let shuffle = self.before_the_shuffle(s, needs, kept, supporters)?;
        // Before the first deck search the searches' line can reach only sometimes (all the
        // goal's copies may be prized): then it is one more option.
        if searches.odds() == 0.0 {
            return Ok(shuffle);
        }
        // A refused Supporter's line is dropped: the searches' line stays.
        let shuffle = match shuffle {
            Decision::Play(command) => match self.after(s, needs, kept, "", Step::Command(command)) {
                Ok(line) => line,
                Err(e) => {
                    self.drop_refused(e, &mut None)?;
                    LineStep::End { reached: false }
                }
            },
            Decision::End => LineStep::End { reached: false },
            Decision::Line(line) => line,
        };
        let (play, print) = self.first_play(s, &searches);
        let mut lines = vec![(play, print, searches)];
        match shuffle {
            LineStep::Options { options, .. } => {
                lines.extend(options.into_iter().map(|o| (o.play, o.print, *o.line)));
            }
            LineStep::End { .. } => {}
            line => {
                let (play, print) = self.first_play(s, &line);
                lines.push((play, print, line));
            }
        }
        if lines.len() == 1 {
            return Ok(self.by(LineRule::SearchesLine, Decision::Line(lines.remove(0).2)));
        }
        Ok(self.by(
            LineRule::SearchesOrSupporter,
            Decision::Line(one_or_options(s, lines)),
        ))
    }

    /// Rule 2's line alone from `s` (`Mode::Searches`). Its odds are kept by the position's
    /// key (`Keys::position`, the goal's alternative): positions with the same key differ only
    /// by which copy of a print is which, so rule 2 plays the same line in both. A position
    /// whose searches' line is known to reach nothing skips working it out again; any other
    /// works it out, for its commands.
    fn searches_line(&self, s: &Session, needs: &[Need]) -> Result<LineStep, SolveError> {
        let key = self.searches_key(s);
        if let Some(key) = &key
            && self.searches.borrow().get(key) == Some(&0.0)
        {
            return Ok(LineStep::End { reached: false });
        }
        let line = self.line(s, needs, Mode::Searches, &[])?;
        if let Some(key) = key {
            self.searches.borrow_mut().insert(key, line.odds());
        }
        Ok(line)
    }

    /// A position's key for `searches_line`; `None` without transpositions.
    fn searches_key(&self, s: &Session) -> Option<super::key::Key> {
        profile!("rules: searches_key");
        if !self.search.speed_ups.transpositions {
            return None;
        }
        let mut key = self.search.keys.position(s, self.search.player)?;
        key.push(self.alternative.get() as u32);
        Some(key)
    }

    /// What a line plays first, for its picker (`option_of`).
    fn first_play(&self, s: &Session, line: &LineStep) -> (OptionPlay, Print) {
        profile!("rules: first_play");
        match line {
            LineStep::Command { command, .. } => self.option_of(s, &Step::Command(command.clone())),
            LineStep::Choice { picks, .. } => self.option_of(s, &Step::Choice(picks.clone())),
            LineStep::Options { options, .. } => (options[0].play, options[0].print.clone()),
            _ => (OptionPlay::Play, Print::new()),
        }
    }

    /// Rules 3 and 4 at a decision with a shuffle-and-draw Supporter to play: every harmless
    /// play first, then each search in the hand played first or kept, the better kept, then
    /// each Supporter (rule 7).
    fn before_the_shuffle(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
        supporters: Vec<Command>,
    ) -> Result<Decision, SolveError> {
        profile!("rules: before_the_shuffle");
        // Each drawing effect usable now (rule 5's) is used now or kept for after the
        // Supporter's draw, all valued by their draw groups, the best kept (M6a 11). Used now,
        // the rules apply again in each of its groups: harmless plays and searches come after
        // it, right before the Supporter.
        let drawing: Vec<Command> = self
            .drawing_abilities(s, needs)
            .into_iter()
            .filter(|c| command_card(c).is_none_or(|card| !kept.contains(&card)))
            .collect();
        if !drawing.is_empty() {
            let split = self.progress.split(drawing.len() + 1);
            let mut keeping = kept.to_vec();
            keeping.extend(drawing.iter().filter_map(command_card));
            let kept_part = split.part(0);
            let kept_line = match self.before_the_shuffle(s, needs, &keeping, supporters) {
                Ok(Decision::Play(command)) => self.after(s, needs, &keeping, "", Step::Command(command)),
                Ok(Decision::End) => Ok(LineStep::End { reached: false }),
                Ok(Decision::Line(line)) => Ok(line),
                Err(e) => Err(e),
            };
            let (play, print) = self.option_of(s, &Step::Command(drawing[0].clone()));
            let keep = match play {
                OptionPlay::Attach => OptionPlay::KeepAttach,
                _ => OptionPlay::KeepAbility,
            };
            drop(kept_part);
            // Kept first, so it stays first when they're equal.
            let mut lines = vec![(keep, print, kept_line)];
            for (i, command) in drawing.into_iter().enumerate() {
                let _part = split.part(i + 1);
                let (play, print) = self.option_of(s, &Step::Command(command.clone()));
                let line = self.after(s, needs, kept, "", Step::Command(command));
                lines.push((play, print, line));
            }
            let line = one_or_options(s, self.not_refused(lines)?);
            return Ok(self.by(LineRule::AbilityNowOrKept, Decision::Line(line)));
        }
        if let Some(command) = self.harmless_play(s) {
            return Ok(self.by(LineRule::HarmlessPlay, Decision::Play(command)));
        }
        if let Some(command) = self.search_finding_nothing(s, needs, kept) {
            self.before_shuffle.set(true);
            return Ok(self.by(LineRule::HarmlessPlay, Decision::Play(command)));
        }
        if let Some(command) = self.costly_thin(s, kept) {
            return self.costly_thin_both_ways(s, needs, kept, command);
        }
        let Some(search) = self.search_before_shuffle(s, kept) else {
            let options = supporters.into_iter().map(Step::Command);
            return Ok(self.by(
                LineRule::Supporter,
                self.best_option(s, needs, kept, "", options)?,
            ));
        };
        // Played first: it and its cost leave the deck, what it finds goes back.
        let card = command_card(&search).expect("a search plays a card");
        let mut after = s.clone();
        self.before_shuffle.set(true);
        let split = self.progress.split(2);
        let played = {
            let _part = split.part(0);
            let _scope = Scope::new();
            let name = self.name_of(s, &search);
            play_step(&mut after, &Step::Command(search.clone()), &name)
                .map_err(|e| self.raised(e))
                .and_then(|nodes| {
                    *self.played.borrow_mut() = name;
                    let rest = self.line(&after, needs, Mode::Any, kept)?;
                    Ok(LineStep::Command {
                        odds: rest.odds(),
                        command: search,
                        nodes,
                        next: Box::new(rest),
                    })
                })
        };
        // Kept: it goes back into the deck as an out.
        let mut keeping = kept.to_vec();
        keeping.push(card);
        let kept = {
            let _part = split.part(1);
            self.line(s, needs, Mode::Any, &keeping)
        };
        drop(split);
        let print = s.state().print_of(card).expect("a card in the hand").to_string();
        // Kept first, so it stays first when they're equal.
        let line = one_or_options(
            s,
            self.not_refused(vec![
                (OptionPlay::Keep, print.clone(), kept),
                (OptionPlay::Play, print, played),
            ])?,
        );
        Ok(self.by(LineRule::SearchPlayedOrKept, Decision::Line(line)))
    }

    /// A costly thin (#121) valued both ways, the better kept: kept, its card and every copy
    /// of its print in the hand go back into the deck with the hand (no other copy is offered
    /// again); made, the rules go on after it, as after a free thin.
    fn costly_thin_both_ways(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
        command: Command,
    ) -> Result<Decision, SolveError> {
        let state = s.state();
        let card = command_card(&command).expect("a thin plays a card");
        let print = state.print_of(card).expect("a card in the hand").to_string();
        let mut keeping = kept.to_vec();
        keeping.extend(
            state.players[self.search.player as usize]
                .hand
                .iter()
                .copied()
                .filter(|&id| state.print_of(id) == Some(print.as_str())),
        );
        // Each option's line starts from the same rules' state.
        let target = self.target.borrow().clone();
        let flags = (
            self.before_shuffle.get(),
            self.paying_for_a_draw.get(),
            self.thinning.get(),
        );
        let split = self.progress.split(2);
        let kept_line = {
            let _part = split.part(0);
            self.line(s, needs, Mode::Any, &keeping)
        };
        *self.target.borrow_mut() = target;
        self.before_shuffle.set(flags.0);
        self.paying_for_a_draw.set(flags.1);
        self.thinning.set(flags.2);
        let (play, _) = self.option_of(s, &Step::Command(command.clone()));
        let made = {
            let _part = split.part(1);
            self.after(s, needs, kept, "", Step::Command(command))
        };
        drop(split);
        // Kept first, so it stays first when they're equal.
        let line = one_or_options(
            s,
            self.not_refused(vec![
                (OptionPlay::Keep, print.clone(), kept_line),
                (play, print, made),
            ])?,
        );
        Ok(self.by(LineRule::CostlyThin, Decision::Line(line)))
    }

    /// The options at a decision, each played and its line valued: the best, the first of
    /// equals. One option is just played. `playing`: the card whose choice it is, for errors.
    fn best_option(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
        playing: &str,
        options: impl Iterator<Item = Step>,
    ) -> Result<Decision, SolveError> {
        profile!("rules: best option");
        let mut options: Vec<Step> = options.collect();
        if options.len() == 1 {
            return Ok(match options.remove(0) {
                Step::Command(command) => Decision::Play(command),
                choice @ Step::Choice(_) => Decision::Line(self.after(s, needs, kept, playing, choice)?),
            });
        }
        // Each option's line starts from the same rules' state: an earlier option's line may
        // have changed it before a later option's choices are answered.
        let target = self.target.borrow().clone();
        let flags = (
            self.before_shuffle.get(),
            self.paying_for_a_draw.get(),
            self.thinning.get(),
        );
        let mut lines = Vec::new();
        let split = self.progress.split(options.len());
        for (i, option) in options.into_iter().enumerate() {
            let _part = split.part(i);
            *self.target.borrow_mut() = target.clone();
            self.before_shuffle.set(flags.0);
            self.paying_for_a_draw.set(flags.1);
            self.thinning.set(flags.2);
            let (play, print) = self.option_of(s, &option);
            let line = self.after(s, needs, kept, playing, option);
            lines.push((play, print, line));
        }
        let lines = self.not_refused(lines)?;
        Ok(if lines.is_empty() {
            Decision::End
        } else {
            Decision::Line(one_or_options(s, lines))
        })
    }

    /// The options whose lines the engine didn't refuse: a refused one is dropped and recorded
    /// as a skip (ADR 0007). When every option is refused, the decision has no line: the first
    /// refusal, for the options, alternatives or draw groups around it to drop. Any other
    /// error is returned as it is.
    fn not_refused(
        &self,
        lines: Vec<(OptionPlay, Print, Result<LineStep, SolveError>)>,
    ) -> Result<Vec<(OptionPlay, Print, LineStep)>, SolveError> {
        let mut refused = None;
        let mut kept = Vec::new();
        for (play, print, line) in lines {
            match line {
                Ok(line) => kept.push((play, print, line)),
                Err(e) => self.drop_refused(e, &mut refused)?,
            }
        }
        match refused {
            Some(e) if kept.is_empty() => Err(e),
            _ => Ok(kept),
        }
    }

    /// Drops a line the engine refused (ADR 0007): records the refusal as a skip, once, and
    /// keeps the first refusal in `first`. Any other error is returned.
    fn drop_refused(&self, e: SolveError, first: &mut Option<SolveError>) -> Result<(), SolveError> {
        let SolveError::Refused { card, step, reason } = &e else {
            return Err(e);
        };
        let skip = Skip {
            card: card.clone(),
            step: step.clone(),
            reason: reason.clone(),
        };
        trace_at!("skipped (the line is dropped): {card}, {step} ({reason})");
        let mut skips = self.skips.borrow_mut();
        if !skips.contains(&skip) {
            skips.push(skip);
        }
        first.get_or_insert(e);
        Ok(())
    }

    /// What an option plays, for its picker: the play and the card.
    fn option_of(&self, s: &Session, step: &Step) -> (OptionPlay, Print) {
        profile!("rules: option_of");
        let state = s.state();
        let print = |id: Id| state.print_of(id).unwrap_or_default().to_string();
        match step {
            Step::Command(Command::PlayBasic { card }) => (OptionPlay::Bench, print(*card)),
            Step::Command(Command::AttachEnergy { card, .. }) => (OptionPlay::Attach, print(*card)),
            Step::Command(Command::Evolve { card, .. }) => (OptionPlay::Play, print(*card)),
            Step::Command(Command::Retreat { to }) => {
                let top = state
                    .players
                    .iter()
                    .flat_map(|p| p.active.iter().chain(&p.bench))
                    .find(|pk| pk.stack[0] == *to)
                    .and_then(|pk| pk.stack.last().copied())
                    .unwrap_or(*to);
                (OptionPlay::Retreat, print(top))
            }
            Step::Command(Command::UseAbility { pokemon }) => {
                let top = state
                    .players
                    .iter()
                    .flat_map(|p| p.active.iter().chain(&p.bench))
                    .find(|pk| pk.stack[0] == *pokemon)
                    .and_then(|pk| pk.stack.last().copied())
                    .unwrap_or(*pokemon);
                (OptionPlay::UseAbility, print(top))
            }
            Step::Command(command) => (
                OptionPlay::Play,
                command_card(command).map(print).unwrap_or_default(),
            ),
            Step::Choice(picks) if picks.is_empty() => (OptionPlay::TakeNothing, String::new()),
            Step::Choice(picks) => {
                let taken = picks.iter().find_map(|pick| match pick {
                    Pick::Print(p) => Some(p.clone()),
                    Pick::Card(id) => Some(print(*id)),
                    _ => None,
                });
                (OptionPlay::Take, taken.unwrap_or_default())
            }
        }
    }

    /// The line that plays `step` from `s`, then follows the rules.
    fn after(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
        playing: &str,
        step: Step,
    ) -> Result<LineStep, SolveError> {
        let _scope = Scope::new();
        let mut next = s.clone();
        let card = match &step {
            Step::Command(command) => {
                self.paying_for_a_draw.set(self.draws_by_ability(s, command));
                self.name_of(s, command)
            }
            Step::Choice(_) => playing.to_string(),
        };
        let nodes = play_step(&mut next, &step, &card).map_err(|e| self.raised(e))?;
        *self.played.borrow_mut() = card;
        let rest = self.line(&next, needs, Mode::Any, kept)?;
        let odds = rest.odds();
        Ok(match step {
            Step::Command(command) => LineStep::Command {
                odds,
                command,
                nodes,
                next: Box::new(rest),
            },
            Step::Choice(picks) => LineStep::Choice {
                odds,
                picks,
                nodes,
                next: Box::new(rest),
            },
        })
    }

    /// Rule 4: the player's draw, split into its draw groups (`sure_outs.rs`: keyed by what
    /// the rules read, each group's chance by the closed form), the rules applied again on
    /// each group's example hand. A chance the groups don't value ends the line unreached.
    fn draw(
        &self,
        s: &Session,
        chance: &crate::engine::Chance,
        needs: &[Need],
        playing: &str,
    ) -> Result<LineStep, SolveError> {
        // The earlier draws' groups are exact only if this draw counts the cards each of them
        // counted as harmless all together: all harmless here, or all in one tracked class
        // (`docs/solver.md`, "One model", "Exactness"). Classes (alike
        // or inert cards) only merge prints: when they would split them (an earlier draw before
        // the first deck search, with classes off), this one is built without.
        let split_by = |draw: &super::sure_outs::Draw| {
            self.harmless.borrow().iter().find_map(|earlier| {
                let mut buckets = earlier
                    .iter()
                    .filter_map(|print| draw.bucket(print).ok().map(|b| (print, b)));
                let (first_print, first) = buckets.next()?;
                // The card it counts apart: of the two, the one in a tracked class.
                buckets
                    .find(|(_, b)| *b != first)
                    .map(|(print, b)| if b.is_none() { first_print } else { print }.clone())
            })
        };
        // While a shuffle is still to come, the harmless cards the line plays before it are
        // counted by class up to their limits; a class merging different cards of them is
        // built without classes.
        trace!("draw ({playing}): harmless stack {}", self.trace_stack());
        let Some(mut draw) = self
            .groups_for(s, chance, needs, true)
            .or_else(|| self.groups_for(s, chance, needs, false))
        else {
            trace!("draw ({playing}): no draw groups value it, unreached");
            return Ok(LineStep::End { reached: false });
        };
        let mut split = split_by(&draw);
        if split.is_some()
            && let Some(plain) = self.groups_for(s, chance, needs, false)
        {
            trace!(
                "draw ({playing}): with classes it splits {}, built again without classes",
                self.trace_prints(split.iter())
            );
            split = split_by(&plain);
            draw = plain;
        }
        trace!(
            "draw ({playing}): {} groups, harmless {}, splits {}",
            draw.groups().len(),
            self.trace_prints(draw.harmless_prints().iter()),
            if split.is_some() {
                self.trace_prints(split.iter())
            } else {
                "nothing".to_string()
            }
        );
        if let Some(card) = split {
            trace_at!(
                "NotExact: {playing}'s draw splits {}, which an earlier draw counted as harmless",
                self.trace_prints(std::iter::once(&card))
            );
            return Err(self.raised(SolveError::NotExact {
                card: self
                    .search
                    .cards
                    .of_print(&card)
                    .map_or_else(|| card.clone(), |c| c.name.clone()),
                draw: playing.to_string(),
            }));
        }
        // A draw already worked out from the same position, inside a group: its value, the
        // branch stored without its line (`groups_of`) and worked out once the best line is
        // chosen (`expand`). Not in the middle of an effect (a Prizes chance in a search, or
        // a search's or a cost's choices still to answer), where the choices left depend on
        // the play that led there.
        let mid_effect =
            draw.prizes || self.before_shuffle.get() || self.paying_for_a_draw.get() || self.thinning.get();
        let key = (self.draws_deep.get() > 0 && !mid_effect)
            .then(|| self.draw_key(s, chance, &draw))
            .flatten();
        if let Some(odds) = key.as_ref().and_then(|key| self.draws.borrow().get(key).copied()) {
            trace!("draw ({playing}): worked out before, odds {odds}");
            return Ok(if odds == 0.0 {
                LineStep::End { reached: false }
            } else {
                unexpanded(odds)
            });
        }
        // Each group played is at least a position: a draw with more groups than the cap has
        // left is Too big before any is played.
        let groups: Vec<_> = draw.groups().into_iter().filter(|g| g.chance != 0.0).collect();
        self.note_draw(playing, draw.drawn(), groups.len() as u64);
        let left = self.max_positions.saturating_sub(self.positions.get());
        if groups.len() as u64 > left {
            trace_at!(
                "Too big: {playing}'s draw has {} groups, {left} positions left",
                groups.len()
            );
            return Err(SolveError::TooBig);
        }
        self.draws_played.set(self.draws_played.get() + 1);
        self.harmless.borrow_mut().push(draw.harmless_prints());
        let line = self.groups_of(s, &draw, groups, needs, playing);
        self.harmless.borrow_mut().pop();
        if let (Some(key), Ok(line)) = (key, &line) {
            self.draws.borrow_mut().insert(key, line.odds());
        }
        line
    }

    /// A draw split into groups (`Search::draw_groups`), thinnable cards kept apart as far as
    /// the turn can still use them (#81). With pieces on the board, by the cards
    /// their ways' requirements read (`piece_outs.rs`, `Rules::pieces_tracked`, M6b 10) and every In hand need's cards,
    /// each counted exactly, every alternative's together.
    fn groups_for(
        &self,
        s: &Session,
        chance: &crate::engine::Chance,
        needs: &[Need],
        classes: bool,
    ) -> Option<super::sure_outs::Draw> {
        profile!("rules: draw groups built");
        // What the earlier draws count together (the harmless stack): a playable kind among
        // them is counted with the rest while the hand holds its limit (`Playable`).
        let together: Vec<_> = self.harmless.borrow().iter().flatten().cloned().collect();
        let Some(board) = &self.board else {
            return self
                .search
                .draw_groups(s, chance, needs, true, classes, Some(&together), true, true);
        };
        let mut tracked = self.pieces_tracked(s);
        tracked.board_plays = self.board_plays(s);
        let decklist = s.record().start.players[self.search.player as usize]
            .deck
            .contents
            .clone()
            .unwrap_or_default();
        for alternative in &board.alternatives {
            let stadium = alternative.stadium.map(|cards| Need { cards, count: 1 });
            for need in alternative.hand.iter().chain(&stadium) {
                for (print, _) in &decklist {
                    let named = self
                        .search
                        .cards
                        .of_print(print)
                        .is_some_and(|card| names(need.cards, print, card));
                    if !named {
                        continue;
                    }
                    match tracked.prints.iter_mut().find(|(p, _)| p == print) {
                        Some((_, cap)) => *cap = None,
                        None => tracked.prints.push((print.clone(), None)),
                    }
                }
            }
        }
        self.search.draw_groups_for(
            s,
            chance,
            &[],
            true,
            classes,
            Some(&together),
            true,
            true,
            Some(&tracked),
        )
    }

    /// A draw's key for the table of draw values (M6a 11): the reference search's key of the
    /// chance step (the position, the chance, what is left of the action, `Search::chance_key`)
    /// with the prints the draw counts together as harmless one class wherever they are, the
    /// goal's alternative, and the prints each earlier draw counted as harmless, which the
    /// check at this draw and every later one reads. Two positions with the same key differ
    /// only by which of the draw's harmless cards are where, so they have the same view and
    /// the same value (`docs/solver.md`, "One model", "Exactness"): a
    /// stored value is the one valuing again would give. Groups that thinned and discarded
    /// the same cards before a Supporter's shuffle reach the same deck and share it. `None`
    /// without transpositions.
    fn draw_key(
        &self,
        s: &Session,
        chance: &crate::engine::Chance,
        draw: &super::sure_outs::Draw,
    ) -> Option<super::key::Key> {
        profile!("rules: draw key");
        let mut key = self.search.chance_key_merging(s, chance, &draw.together())?;
        key.push(self.alternative.get() as u32);
        for earlier in self.harmless.borrow().iter() {
            let mut prints = earlier.clone();
            prints.sort_unstable();
            for print in prints {
                key.push(u32::MAX);
                key.extend(print.bytes().map(u32::from));
            }
            key.push(u32::MAX - 1);
        }
        Some(key)
    }

    /// Rule 4's draw split into its groups (`draw`).
    fn groups_of(
        &self,
        s: &Session,
        draw: &super::sure_outs::Draw,
        groups: Vec<super::sure_outs::Group>,
        needs: &[Need],
        playing: &str,
    ) -> Result<LineStep, SolveError> {
        profile!("rules: draw groups played");
        let mut outcomes = Vec::new();
        let mut no_way = Others {
            count: 0,
            chance: 0.0,
            odds: 0.0,
        };
        let mut odds = 0.0;
        // A `Prizes` chance comes in the middle of a search's effect: each group answers its
        // choices for the play as it was, whatever the groups before it set.
        let playing_as = (
            self.target.borrow().clone(),
            self.before_shuffle.get(),
            self.paying_for_a_draw.get(),
            self.thinning.get(),
        );
        let mut refused = None;
        let mut played = false;
        let mut report = DrawReport {
            line: Vec::new(),
            card: playing.to_string(),
            kind: if draw.prizes {
                ChanceStep::Prizes
            } else {
                ChanceStep::Draw
            },
            harmless: draw.harmless_prints(),
            stack: {
                // Without this draw's own entry, the last.
                let stack = self.harmless.borrow();
                stack[..stack.len().saturating_sub(1)].to_vec()
            },
            groups: Vec::new(),
        };
        // A group's entry in the report: unreached, until its line says otherwise.
        let entry =
            |cards: Vec<GroupCards>, chance: f64, example: Outcome, source: GroupSource| GroupReport {
                cards,
                chance,
                odds: 0.0,
                example,
                thinning: None,
                source,
            };
        let refusal = |e: &SolveError| match e {
            SolveError::Refused { card, step, reason } => Some(GroupSource::Refused {
                card: card.clone(),
                step: step.clone(),
                reason: reason.clone(),
            }),
            _ => None,
        };
        // Only groups that can happen (`draw`).
        let split = self.progress.split(groups.len());
        for (i, group) in groups.into_iter().enumerate() {
            let _part = split.part(i);
            let _scope = Scope::new();
            *self.target.borrow_mut() = playing_as.0.clone();
            self.before_shuffle.set(playing_as.1);
            self.paying_for_a_draw.set(playing_as.2);
            self.thinning.set(playing_as.3);
            let example = draw.example(&group);
            let name = draw.name(&group);
            let mut named = draw.named(&group, &example);
            trace!(
                "group {}: chance {}, example {example:?}",
                self.trace_group(&name),
                group.chance
            );
            trace_step!("{playing}'s draw: {}", self.trace_group(&name));
            let mut next = s.clone();
            let written = next.record().nodes.len();
            // A group whose example hand or line the engine refuses has no line: unreached,
            // worth 0, a lower bound (ADR 0007).
            if let Err(reason) = next.call(example.clone()) {
                trace_at!("refused: {playing}, its draw ({reason:?})");
                let e = self.raised(SolveError::Refused {
                    card: playing.to_string(),
                    step: "its draw".into(),
                    reason: format!("{reason:?}"),
                });
                if let Some(source) = refusal(&e) {
                    report
                        .groups
                        .push(entry(name.clone(), group.chance, example.clone(), source));
                }
                self.drop_refused(e, &mut refused)?;
                no_way.count += 1;
                no_way.chance += group.chance;
                continue;
            }
            let nodes = next.record().nodes[written..].to_vec();
            // No line reaches the goal where the ceiling (`ceiling.rs`) is 0: the group is
            // worth 0 (every Riolu prized). Mid-effect only its part that reads where the
            // goal's cards are, which is looser, so still above every line. From a known deck
            // the group's line finds its 0 itself, so the ceiling isn't worked out there.
            if !draw.deck_known() && self.search.ceiling_of(&next, true) == Some(0.0) {
                trace!("group skipped: its ceiling is 0");
                report.groups.push(entry(
                    name.clone(),
                    group.chance,
                    example.clone(),
                    GroupSource::Ceiling,
                ));
                played = true;
                no_way.count += 1;
                no_way.chance += group.chance;
                continue;
            }
            // What a later draw must count together for this group (`Draw::harmless_prints_in`).
            if let Some(top) = self.harmless.borrow_mut().last_mut() {
                *top = draw.harmless_prints_in(&group);
            }
            self.draws_deep.set(self.draws_deep.get() + 1);
            let line = self.chosen_again(
                needs,
                |needs| {
                    *self.target.borrow_mut() = playing_as.0.clone();
                    self.before_shuffle.set(playing_as.1);
                    self.paying_for_a_draw.set(playing_as.2);
                    self.thinning.set(playing_as.3);
                    self.group_rules
                        .borrow_mut()
                        .push((self.depth.get() + 1, Vec::new()));
                    let line = self.line(&next, needs, Mode::Any, &[]);
                    let rules = self
                        .group_rules
                        .borrow_mut()
                        .pop()
                        .map(|(_, rules)| rules)
                        .unwrap_or_default();
                    line.map(|line| (line, rules))
                },
                |(line, _)| line.odds(),
            );
            self.draws_deep.set(self.draws_deep.get() - 1);
            let (line, rules) = match line {
                Ok(line) => line,
                Err(e) => {
                    if let Some(source) = refusal(&e) {
                        report
                            .groups
                            .push(entry(name.clone(), group.chance, example.clone(), source));
                    }
                    self.drop_refused(e, &mut refused)?;
                    no_way.count += 1;
                    no_way.chance += group.chance;
                    continue;
                }
            };
            played = true;
            trace!("group value {}", line.odds());
            let thinning = self.thinning_plays(s, &next, &line, &named);
            for (_, print) in &thinning {
                if !named.contains(print) {
                    named.push(print.clone());
                }
            }
            let value = line.odds();
            report.groups.push(GroupReport {
                odds: value,
                thinning: (!thinning.is_empty()).then_some(thinning.len() as u32),
                ..entry(
                    name.clone(),
                    group.chance,
                    example.clone(),
                    GroupSource::Line { rules },
                )
            });
            odds += group.chance * value;
            if value == 0.0 {
                no_way.count += 1;
                no_way.chance += group.chance;
                continue;
            }
            // A line that reaches a draw answered from the table is stored without its line,
            // worked out once the best line is chosen (`expand`).
            let next = (!reaches_unexpanded(&line)).then(|| Box::new(line));
            outcomes.push(ChanceBranch {
                outcome: example,
                picks: None,
                chance: group.chance,
                odds: value,
                nodes,
                next,
                group: Some(name),
                named: Some(named),
                groups: None,
                thinning: (!thinning.is_empty()).then_some(thinning.len() as u32),
            });
        }
        // Every group refused: the draw has no line.
        if let (false, Some(e)) = (played, refused) {
            return Err(e);
        }
        outcomes.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        let outcomes = self.shown_as_one(outcomes, needs);
        Ok(LineStep::Chance {
            odds,
            kind: if draw.prizes {
                ChanceStep::Prizes
            } else {
                ChanceStep::Draw
            },
            outcomes,
            no_way: (no_way.count > 0).then_some(no_way),
            report: Annex(Some(Box::new(report))),
        })
    }

    /// The cards a draw group drew that its line plays before its next draw and that its name
    /// doesn't count: plays to thin the deck (owner, 2026-12-04: they tell apart groups with
    /// the same outs). `before`: the session before the draw; `after`: after it.
    fn thinning_plays(
        &self,
        before: &Session,
        after: &Session,
        line: &LineStep,
        named: &[Print],
    ) -> Vec<(Id, Print)> {
        profile!("rules: thinning plays");
        let player = self.search.player as usize;
        let held = &before.state().players[player].hand;
        let state = after.state();
        let drawn: Vec<Id> = state.players[player]
            .hand
            .iter()
            .filter(|id| !held.contains(id))
            .copied()
            .collect();
        let mut plays = Vec::new();
        let mut step = line;
        loop {
            match step {
                LineStep::Command { command, next, .. } => {
                    if let Command::PlayCard { card } | Command::PlayBasic { card } = command
                        && drawn.contains(card)
                        && let Some(print) = state.print_of(*card)
                        && !named.iter().any(|p| p == print)
                        && !takes_nothing(next)
                    {
                        plays.push((*card, print.to_string()));
                    }
                    step = next;
                }
                LineStep::Choice { next, .. } => step = next,
                LineStep::Options { options, .. } => step = &options[0].line,
                LineStep::Chance { .. } | LineStep::End { .. } => return plays,
            }
        }
    }

    /// A draw's groups as shown (owner, 2026-12-04): groups with the same name by their outs,
    /// the same count of thinning cards and the same odds are one entry, and so are two that differ only by one goal card for
    /// another drawn as often ("Riolu or Solrock"). An entry's chance is its groups' sum, its
    /// odds theirs; its example hand and line are its likeliest group's with a line. Valuing is done: this
    /// only changes what the tree lists. `outcomes` likeliest first.
    fn shown_as_one(&self, outcomes: Vec<ChanceBranch>, needs: &[Need]) -> Vec<ChanceBranch> {
        let same_odds = |a: f64, b: f64| (a - b).abs() <= 1e-9;
        let goal_card = |print: &Print| {
            self.search
                .cards
                .of_print(print)
                .is_some_and(|card| needs.iter().any(|need| names(need.cards, print, card)))
        };
        let mut shown: Vec<ChanceBranch> = Vec::new();
        // The entry's example hand and line are its likeliest group's with a line (one answered
        // from the table of draw values has none until opened).
        let join = |into: &mut ChanceBranch, other: &ChanceBranch| {
            into.chance += other.chance;
            into.groups = Some(into.groups.unwrap_or(1) + other.groups.unwrap_or(1));
            if into.next.is_none() && other.next.is_some() {
                into.outcome = other.outcome.clone();
                into.nodes = other.nodes.clone();
                into.next = other.next.clone();
                into.named = other.named.clone();
            }
        };
        // Entries that differ only by the thinnable cards drawn (#81) are one too, named by
        // their outs alone, when every entry with those outs has the same odds: the thinnable
        // cards are named only where they tell entries apart.
        let outs_only = |group: &Option<Vec<GroupCards>>| {
            group
                .as_ref()
                .map(|g| g.iter().filter(|c| !c.thinnable).cloned().collect::<Vec<_>>())
        };
        // One pass over the entries, by their outs and thinning count: a draw can have tens of
        // thousands of groups (a Prizes chance with many thinnable classes), far too many to
        // compare each with every other.
        struct Kind {
            outs: Option<Vec<GroupCards>>,
            thinning: Option<u32>,
            odds: f64,
            one_odds: bool,
        }
        let mut by_outs: Vec<Kind> = Vec::new();
        let kinds: Vec<usize> = outcomes
            .iter()
            .map(|o| {
                let outs = outs_only(&o.group);
                match by_outs
                    .iter()
                    .position(|k| k.outs == outs && k.thinning == o.thinning)
                {
                    Some(i) => {
                        by_outs[i].one_odds &= same_odds(by_outs[i].odds, o.odds);
                        i
                    }
                    None => {
                        by_outs.push(Kind {
                            outs,
                            thinning: o.thinning,
                            odds: o.odds,
                            one_odds: true,
                        });
                        by_outs.len() - 1
                    }
                }
            })
            .collect();
        let alike: Vec<bool> = kinds.iter().map(|&i| by_outs[i].one_odds).collect();
        for (branch, alike) in outcomes.into_iter().zip(alike) {
            let name = |b: &ChanceBranch| {
                if alike {
                    outs_only(&b.group)
                } else {
                    b.group.clone()
                }
            };
            match shown.iter_mut().find(|s| {
                name(s) == name(&branch) && s.thinning == branch.thinning && same_odds(s.odds, branch.odds)
            }) {
                Some(s) => {
                    // The thinnable cards of either name, no longer named.
                    let gone: Vec<Print> = if s.group == branch.group {
                        Vec::new()
                    } else {
                        s.group
                            .iter()
                            .chain(&branch.group)
                            .flatten()
                            .filter(|c| c.thinnable)
                            .flat_map(|c| c.prints.iter().cloned())
                            .collect()
                    };
                    if s.group != branch.group {
                        s.group = outs_only(&s.group);
                    }
                    join(s, &branch);
                    let outs: Vec<Print> = s.group.iter().flatten().flat_map(|c| c.prints.clone()).collect();
                    if let Some(named) = &mut s.named {
                        named.retain(|p| !gone.contains(p) || outs.contains(p));
                    }
                }
                None => shown.push(branch),
            }
        }
        // Then the ones that differ by one goal card, until none do.
        loop {
            let mut found = None;
            'pairs: for i in 0..shown.len() {
                for j in i + 1..shown.len() {
                    if !same_odds(shown[i].odds, shown[j].odds) || shown[i].thinning != shown[j].thinning {
                        continue;
                    }
                    let (Some(a), Some(b)) = (&shown[i].group, &shown[j].group) else {
                        continue;
                    };
                    if let Some(merged) = one_goal_card_apart(a, b, &goal_card) {
                        found = Some((i, j, merged));
                        break 'pairs;
                    }
                }
            }
            let Some((i, j, merged)) = found else { break };
            let other = shown.remove(j);
            join(&mut shown[i], &other);
            shown[i].group = Some(merged);
        }
        shown.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        shown
    }

    fn count(&self) -> Result<(), SolveError> {
        let n = self.positions.get() + 1;
        self.positions.set(n);
        self.progress.at(n);
        if n > self.max_positions {
            return Err(SolveError::TooBig);
        }
        if crate::memory::held().is_some_and(|held| held > self.max_memory) {
            self.over_memory.set(true);
            return Err(SolveError::TooBig);
        }
        Ok(())
    }

    /// Rule 2, search for what's missing: a search that finds a missing goal card. When
    /// several could, no cost before a cost, then the narrowest filter; the part with the
    /// fewest searches that can find it goes first. When none can, a search that finds an out
    /// that searches (Ultra Ball for Meowth ex, whose Ability finds a Supporter).
    fn next_play(&self, s: &Session, needs: &[Need]) -> Option<(LineRule, Command)> {
        profile!("rules: next_play");
        if let Some(command) = self.goal_search(s, needs) {
            return Some((LineRule::GoalSearch, command));
        }
        let searches = self.searches(s);
        let pools = self.pools(s);
        let searching_outs = self.searching_outs(s);
        searches
            .iter()
            .filter(|h| pools.finds(&h.effects, &|print, _| searching_outs.iter().any(|p| p == print)))
            .filter(|h| self.has_room(s, needs, h, None))
            .min_by(|a, b| a.preference.cmp(&b.preference))
            .map(|h| (LineRule::OutSearch, h.command.clone()))
    }

    /// Rule 2's search for a missing goal card (`next_play`), its part kept as the target;
    /// none: the target cleared.
    fn goal_search(&self, s: &Session, needs: &[Need]) -> Option<Command> {
        profile!("rules: goal_search");
        let missing = self.missing(s, needs);
        let searches = self.searches(s);
        let pools = self.pools(s);
        let finds =
            |search: &HandSearch, wanted: &dyn Fn(&str, &Card) -> bool| pools.finds(&search.effects, wanted);
        let mut best: Option<(usize, &HandSearch, &CardGroup)> = None;
        for group in &missing {
            let able: Vec<&HandSearch> = searches
                .iter()
                .filter(|h| finds(h, &|print, card| names(group, print, card)))
                .filter(|h| self.has_room(s, needs, h, Some(group)))
                .collect();
            let Some(pick) = able.iter().min_by(|a, b| a.preference.cmp(&b.preference)) else {
                continue;
            };
            if best.is_none_or(|(n, b, _)| (able.len(), &pick.preference) < (n, &b.preference)) {
                best = Some((able.len(), pick, group));
            }
        }
        if let Some((_, pick, group)) = best {
            *self.target.borrow_mut() = Some(group.clone());
            return Some(pick.command.clone());
        }
        *self.target.borrow_mut() = None;
        None
    }

    /// Rule 2 past the goal cards (M6a 16, `docs/solver.md`, "Outs", Rule 2): for each kind of
    /// out a search can take from the deck (`wanted_outs`), the preferred search that finds
    /// one, its cost paid from spare cards. Each is an option, valued by its own line; the
    /// search's choice offers each kind again (`out_options`).
    fn out_searches(&self, s: &Session, needs: &[Need]) -> Vec<Command> {
        profile!("rules: out_searches");
        *self.target.borrow_mut() = None;
        let searches = self.searches(s);
        let pools = self.pools(s);
        let mut commands: Vec<Command> = Vec::new();
        for (_, prints) in self.wanted_outs(s) {
            let pick = searches
                .iter()
                .filter(|h| pools.finds(&h.effects, &|print, _| prints.iter().any(|p| p == print)))
                .filter(|h| self.has_room(s, needs, h, None))
                .min_by(|a, b| a.preference.cmp(&b.preference));
            if let Some(h) = pick
                && !commands.contains(&h.command)
            {
                commands.push(h.command.clone());
            }
        }
        commands
    }

    /// The outs in the deck a search could take past the goal cards, by kind (an out that
    /// searches, a recovery, a draw, a requirement card the hand doesn't cover for every use
    /// left: ticket M6a 12's `hand_covers`), in `OutKind`'s order.
    fn wanted_outs(&self, s: &Session) -> Vec<(OutKind, Vec<Print>)> {
        profile!("rules: wanted_outs");
        let (outs, _) = self.outs_and_kinds(s);
        let mut found: Vec<(OutKind, Vec<Print>)> = Vec::new();
        for out in &outs.outs {
            let wanted = match out.kind {
                OutKind::Named => false,
                OutKind::Requirement => self
                    .search
                    .cards
                    .of_print(&out.print)
                    .is_some_and(|card| !self.hand_covers(s, &outs, &out.print, card)),
                OutKind::Search | OutKind::Recovery | OutKind::Draw => true,
            };
            if !wanted {
                continue;
            }
            match found.iter_mut().find(|(kind, _)| *kind == out.kind) {
                Some((_, prints)) => prints.push(out.print.clone()),
                None => found.push((out.kind, vec![out.print.clone()])),
            }
        }
        found.sort_by_key(|(kind, _)| *kind);
        found
    }

    /// A search's choice answered past the goal cards (`answer` took one out, the first kind
    /// of `wanted_outs`): one pick per kind of out it offers, each an option. Empty otherwise.
    fn out_options(&self, s: &Session, choice: &crate::engine::Choice, picks: &[Pick]) -> Vec<Pick> {
        profile!("rules: out_options");
        if choice.kind != ChoiceKind::Search || self.thinning.get() || self.before_shuffle.get() {
            return Vec::new();
        }
        let options = self.out_picks(s, choice);
        match picks {
            [pick] if options.contains(pick) => options,
            _ => Vec::new(),
        }
    }

    /// One pick of the choice's options per kind of `wanted_outs`, in its order.
    fn out_picks(&self, s: &Session, choice: &crate::engine::Choice) -> Vec<Pick> {
        profile!("rules: out_picks");
        if choice.max == 0 {
            return Vec::new();
        }
        let mut picks: Vec<Pick> = Vec::new();
        for (_, prints) in self.wanted_outs(s) {
            let found = choice.options.iter().find(|o| {
                self.option_card(s, o)
                    .is_some_and(|(p, _)| prints.iter().any(|q| q == p))
            });
            if let Some(pick) = found
                && !picks.contains(pick)
            {
                picks.push(pick.clone());
            }
        }
        picks
    }

    /// A search's option as a print and its card: a print from the deck, a card from the
    /// discard pile (public, so the options are cards).
    fn option_card<'s>(&'s self, s: &'s Session, option: &'s Pick) -> Option<(&'s str, &'s Card)> {
        let print = match option {
            Pick::Print(print) => print.as_str(),
            Pick::Card(id) => s.state().print_of(*id)?,
            _ => return None,
        };
        Some((print, self.search.cards.of_print(print)?))
    }

    /// The legal plays of a Supporter in the hand whose effect is "shuffle your hand into your
    /// deck, then draw n", one per print, the one that draws the most first (rule 7: each is
    /// an option, valued by its own draw groups).
    fn shuffle_and_draw(&self, s: &Session) -> Vec<Command> {
        profile!("rules: shuffle_and_draw");
        let state = s.state();
        let legal = self.legal(s);
        let mut found: Vec<(Command, (u32, u32), &str)> = Vec::new();
        for &card in &state.players[self.search.player as usize].hand {
            let command = Command::PlayCard { card };
            let (Some(draws), Some(print)) = (self.draws(s, card), state.print_of(card)) else {
                continue;
            };
            if legal.contains(&command) && !found.iter().any(|(_, _, p)| *p == print) {
                found.push((command, draws, print));
            }
        }
        // Stable: the first of equals stays first.
        found.sort_by_key(|f| std::cmp::Reverse(f.1));
        found.into_iter().map(|(command, _, _)| command).collect()
    }

    /// When the rules' answer to a search takes a shuffle-and-draw Supporter: every such
    /// Supporter the search offers, the one that draws the most first (rule 7's options).
    fn supporter_options(&self, s: &Session, choice: &crate::engine::Choice, picks: &[Pick]) -> Vec<Pick> {
        profile!("rules: supporter_options");
        let [Pick::Print(taken)] = picks else {
            return Vec::new();
        };
        if choice.kind != ChoiceKind::Search || self.draws_of(s, taken).is_none() {
            return Vec::new();
        }
        let mut options: Vec<(Pick, (u32, u32))> = choice
            .options
            .iter()
            .filter_map(|o| match o {
                Pick::Print(print) => Some((o.clone(), self.draws_of(s, print)?)),
                _ => None,
            })
            .collect();
        options.sort_by_key(|o| std::cmp::Reverse(o.1));
        options.dedup_by(|a, b| a.0 == b.0);
        options.into_iter().map(|(pick, _)| pick).collect()
    }

    /// The fewest and most cards a card draws, worked out now, if it is a shuffle-and-draw
    /// Supporter.
    fn draws(&self, s: &Session, card: Id) -> Option<(u32, u32)> {
        let print = s.state().print_of(card)?;
        self.draws_of(s, print)
    }

    fn draws_of(&self, s: &Session, print: &str) -> Option<(u32, u32)> {
        draw_range(self.search.cards, s.state(), self.search.player, print)
    }

    /// Rule 2's search for a draw: with no shuffle-and-draw Supporter in the hand and the
    /// turn's Supporter not played, the preferred search that can find one in the deck
    /// (Meowth ex's Last-Ditch Catch). Its search takes the one that draws the most (rule 7).
    fn search_for_a_draw(&self, s: &Session, needs: &[Need]) -> Option<Command> {
        profile!("rules: search_for_a_draw");
        let state = s.state();
        if supporter_played_this_turn(state, self.search.cards, self.search.player) {
            return None;
        }
        let pools = self.pools(s);
        self.searches(s)
            .into_iter()
            .filter(|h| pools.finds(&h.effects, &|print, _| self.draws_of(s, print).is_some()))
            .filter(|h| self.has_room(s, needs, h, None))
            .min_by(|a, b| a.preference.cmp(&b.preference))
            .map(|h| h.command)
    }

    /// Rule 5's order between rule 2's next search and a drawing Ability (owner, 2026-12-04),
    /// where it is provable, else both valued:
    /// - the search finds every goal card still short, and every card in the deck the draw
    ///   could matter for (a drawing out, a card an out needs): draw first, then the search
    ///   takes whatever is still short. Couple the two lines: when the draw would take the
    ///   card the search took, it takes another, and the search, still free, finds anything
    ///   that card mattered for;
    /// - another goal card still short has no search, and the search finds one part: search
    ///   first. It takes its card either way, and the draw then comes from a smaller deck with
    ///   the same copies of the rest;
    /// - no search finds a goal card or an out: a search whose filter passes a card in the deck
    ///   that is none of those is played first, taking it out of the deck (a thin): a smaller
    ///   deck with the same outs never lowers the draw's odds.
    fn search_or_draw(&self, s: &Session, needs: &[Need]) -> Order {
        profile!("rules: search_or_draw");
        let Some(command) = self.goal_search(s, needs) else {
            // Searches for other kinds of out (a searching out such as Meowth ex, a requirement
            // card the hand doesn't cover for every use left): each valued beside the draws.
            let outs = self.out_searches(s, needs);
            if !outs.is_empty() {
                return Order::Both(outs);
            }
            let thin = self
                .thinning_search(s, needs)
                .filter(|_| self.search.thinning.searches());
            return thin.map_or(Order::DrawFirst, |c| {
                self.thinning.set(true);
                Order::SearchFirst(c)
            });
        };
        let Some(target) = self.target.borrow().clone() else {
            return Order::Both(vec![command]);
        };
        let missing = self.missing(s, needs);
        let pools = self.pools(s);
        let deck = &pools.deck;
        let searches = self.searches(s);
        let Some(search) = searches.iter().find(|h| h.command == command) else {
            return Order::Both(vec![command]);
        };
        let finds = |h: &HandSearch, g: &CardGroup| pools.finds(&h.effects, &|p, c| names(g, p, c));
        let found = missing.iter().filter(|g| finds(search, g)).count();
        let unsearched = missing.iter().any(|g| !searches.iter().any(|h| finds(h, g)));
        if unsearched && found == 1 {
            return Order::SearchFirst(command);
        }
        if found == missing.len() {
            let (outs, kinds) = self.outs_and_kinds(s);
            let matters = |print: &str| {
                outs.kind_of(print) == Some(OutKind::Requirement)
                    || kinds.iter().any(|(p, kind)| p == print && *kind == OutKind::Draw)
            };
            let covered = deck
                .iter()
                .filter(|(print, _)| matters(print))
                .all(|(print, _)| pools.finds(&search.effects, &|p, _| p == print));
            if covered {
                *self.target.borrow_mut() = None;
                return Order::DrawFirst;
            }
        }
        *self.target.borrow_mut() = Some(target);
        Order::Both(vec![command])
    }

    /// A search in the hand that finds no useful card in the deck (a goal card still short, an
    /// out, or a requirement card the hand doesn't cover), but some other card it can take out (rule
    /// 5's thin), its cost paid from spare cards: the first by the fixed preference.
    fn thinning_search(&self, s: &Session, needs: &[Need]) -> Option<Command> {
        profile!("rules: thinning_search");
        let deck = self.deck_prints(s);
        let useful = self.useful_finds(s, needs);
        // A thin takes a card out of the deck: only a search of the deck.
        self.searches(s)
            .into_iter()
            .filter(|h| deck_only(&h.effects))
            .filter(|h| !deck.iter().any(|(p, c)| useful(p, c) && h.filter_passes(c)))
            .filter(|h| deck.iter().any(|(p, c)| !useful(p, c) && h.filter_passes(c)))
            .filter(|h| self.has_room(s, needs, h, None))
            .min_by(|a, b| a.preference.cmp(&b.preference))
            .map(|h| h.command)
    }

    /// Whether a card a search could find is useful: a card the ways left are still short of,
    /// an out, or a requirement card the hand doesn't cover for every use left this turn.
    fn useful_finds<'s>(&'s self, s: &'s Session, needs: &'s [Need]) -> impl Fn(&str, &Card) -> bool + 's {
        profile!("rules: useful_finds");
        let missing = self.missing(s, needs);
        let (outs, _) = self.outs_and_kinds(s);
        move |print: &str, card: &Card| {
            missing.iter().any(|g| names(g, print, card))
                || match outs.kind_of(print) {
                    Some(OutKind::Requirement) => !self.hand_covers(s, &outs, print, card),
                    kind => kind.is_some(),
                }
        }
    }

    /// The answer to a thinning search's choice (rule 5): its discard takes spare cards, its
    /// search one card that is no goal card or out, else a requirement card the hand already
    /// covers.
    fn answer_thinning(&self, s: &Session, choice: &crate::engine::Choice, needs: &[Need]) -> Vec<Pick> {
        if choice.kind == ChoiceKind::Search {
            let (outs, _) = self.outs_and_kinds(s);
            let takes = |o: &&Pick, covered: bool| {
                let Pick::Print(print) = o else { return false };
                self.search.cards.of_print(print).is_some_and(|card| {
                    !self.search.needs.names(print, card)
                        && match outs.kind_of(print) {
                            None => true,
                            Some(OutKind::Requirement) => covered && self.hand_covers(s, &outs, print, card),
                            Some(_) => false,
                        }
                })
            };
            return choice
                .options
                .iter()
                .find(|o| takes(o, false))
                .or_else(|| choice.options.iter().find(|o| takes(o, true)))
                .cloned()
                .into_iter()
                .collect();
        }
        self.discard_picks(s, choice, needs, None, false)
    }

    /// The discard choice's picks for a discard by count (`discard_choice`), its least number
    /// of the cards offered; none when it can't be paid.
    fn discard_picks(
        &self,
        s: &Session,
        choice: &crate::engine::Choice,
        needs: &[Need],
        target: Option<&CardGroup>,
        requirements: bool,
    ) -> Vec<Pick> {
        let offered = |id: Id| choice.options.contains(&Pick::Card(id));
        let cost = Cost {
            target,
            requirements,
            played: None,
        };
        self.discard_choice(s, needs, &cost, choice.min as usize, &offered)
            .unwrap_or_default()
            .into_iter()
            .map(Pick::Card)
            .collect()
    }

    /// Whether the hand already covers a requirement card for every use the rest of the turn has
    /// (`outs::hand_covers`), counting each Basic in the hand whose drawing Ability rule 5
    /// could bench and use.
    fn hand_covers(&self, s: &Session, outs: &Outs, print: &str, card: &Card) -> bool {
        let state = s.state();
        let player = self.search.player;
        let legal = self.legal(s);
        let benched: Vec<(&Script, Option<&'static str>)> = state.players[player as usize]
            .hand
            .iter()
            .filter(|&&id| legal.contains(&Command::PlayBasic { card: id }))
            .filter_map(|&id| {
                let print = state.print_of(id)?;
                let script = self.drawing_ability(print)?;
                let card = self.search.cards.of_print(print)?;
                let CardEffect::Pokemon(pokemon) = &cards::of(&card.id)?.effect else {
                    return None;
                };
                Some((script, pokemon.ability.as_ref()?.one_per_turn_named))
            })
            .collect();
        let decklist = s.record().start.players[player as usize].deck.contents.as_ref();
        hand_covers(
            self.search.cards,
            state,
            player,
            decklist,
            self.search.speed_ups.ability_copies,
            outs,
            (print, card),
            &benched,
        )
    }

    /// Rule 5: the uses of an Ability in play whose effect is a plain draw (the player draws n,
    /// nothing else), legal now, whose costs (discards from the hand) are paid from spare
    /// cards; and the Basic Pokémon in the hand with such an Ability that could use it once
    /// benched. One per print. Read by effect, never by card name.
    fn drawing_abilities(&self, s: &Session, needs: &[Need]) -> Vec<Command> {
        profile!("rules: drawing_abilities");
        if self.missing(s, needs).is_empty() {
            return Vec::new();
        }
        let mut found = self.drawing_abilities_in_play(s, needs);
        let state = s.state();
        let legal = self.legal(s);
        let mut benched: Vec<&str> = Vec::new();
        for &card in &state.players[self.search.player as usize].hand {
            let command = Command::PlayBasic { card };
            let Some(print) = state.print_of(card) else {
                continue;
            };
            if benched.contains(&print) || !legal.contains(&command) {
                continue;
            }
            if self.drawing_ability(print).is_none() {
                self.trace_left_out(print, "benched from the hand");
                continue;
            }
            let mut after = s.clone();
            if after.submit(command.clone()).is_err() || !matches!(after.pause(), Pause::Commands(_)) {
                continue;
            }
            let usable = self
                .drawing_abilities_in_play(&after, needs)
                .contains(&Command::UseAbility { pokemon: card });
            if usable {
                benched.push(print);
                found.push(command);
            } else {
                trace!("rule 5 leaves out {print}'s Ability: benched from the hand, it couldn't be used");
            }
        }
        // An Energy in the hand whose attach trigger is a plain draw (Enriching Energy),
        // attached from the hand: one per print, onto the first Pokémon the engine offers.
        let mut attached: Vec<&str> = Vec::new();
        for &card in &state.players[self.search.player as usize].hand {
            let Some(print) = state.print_of(card) else {
                continue;
            };
            if attached.contains(&print) || self.plain_draw_attach(print).is_none() {
                continue;
            }
            let command = legal
                .iter()
                .find(|c| matches!(c, Command::AttachEnergy { card: c, .. } if *c == card));
            if let Some(command) = command {
                attached.push(print);
                found.push(command.clone());
            }
        }
        found
    }

    /// The script of the print's attach trigger, if it fires onto any Pokémon and its effect is
    /// a plain draw (rule 5: Enriching Energy).
    fn plain_draw_attach(&self, print: &str) -> Option<&'static Script> {
        let card = self.search.cards.of_print(print)?;
        let CardEffect::Energy(energy) = &cards::of(&card.id)?.effect else {
            return None;
        };
        let trigger = energy.on_attach.as_ref().filter(|t| t.onto.is_none())?;
        plain_draw(&trigger.script).then_some(&trigger.script)
    }

    /// Rule 5's uses of an Ability in play (`drawing_abilities`).
    fn drawing_abilities_in_play(&self, s: &Session, needs: &[Need]) -> Vec<Command> {
        profile!("rules: drawing_abilities_in_play");
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        let legal = self.legal(s);
        let mut found: Vec<(Command, &str)> = Vec::new();
        for pk in me.active.iter().chain(&me.bench) {
            let command = Command::UseAbility { pokemon: pk.stack[0] };
            let Some(print) = pk.stack.last().and_then(|&id| state.print_of(id)) else {
                continue;
            };
            if !legal.contains(&command) {
                continue;
            }
            let Some(script) = self.drawing_ability(print) else {
                self.trace_left_out(print, "in play");
                continue;
            };
            if !self.pays(s, needs, None, true, Some(pk.stack[0]), script) {
                trace!("rule 5 leaves out {print}'s Ability: its cost can't be paid from spare cards");
            } else if found.iter().any(|(_, p)| *p == print) {
                trace!("rule 5 leaves out {print}'s Ability: limited to one per print, another copy is used");
            } else {
                found.push((command, print));
            }
        }
        found.into_iter().map(|(command, _)| command).collect()
    }

    /// With the trace on (`docs/solver.md`, "Tracing a line"): a legal use of an Ability that
    /// draws for its player but isn't rule 5's (`drawing_ability`) names it and why, so a missed
    /// line shows its cause. An Ability that doesn't draw isn't rule 5's to use.
    fn trace_left_out(&self, print: &str, at: &str) {
        #[cfg(feature = "trace")]
        {
            let Some(card) = self.search.cards.of_print(print) else {
                return;
            };
            let Some(CardEffect::Pokemon(pokemon)) = cards::of(&card.id).map(|def| &def.effect) else {
                return;
            };
            let activated = pokemon.ability.as_ref().filter(|a| a.trigger.is_none());
            if activated.is_some_and(|a| draws_own(&a.script)) {
                trace!(
                    "rule 5 leaves out {print}'s Ability ({at}): it has an effect no line rule classifies"
                );
            }
        }
        #[cfg(not(feature = "trace"))]
        let _ = (print, at);
    }

    /// The script of the print's activated Ability, if it draws for its player (rule 5,
    /// `draws_for_player`).
    fn drawing_ability(&self, print: &str) -> Option<&'static Script> {
        way_facts::drawing_ability(self.search.cards.of_print(print)?)
    }

    /// Whether the command uses a drawing Ability (rule 5).
    fn draws_by_ability(&self, s: &Session, command: &Command) -> bool {
        profile!("rules: draws_by_ability");
        let Command::UseAbility { pokemon } = command else {
            return false;
        };
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        me.active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack[0] == *pokemon)
            .and_then(|pk| state.print_of(*pk.stack.last()?))
            .is_some_and(|print| self.drawing_ability(print).is_some())
    }

    /// Rule 3: the first search Item in the hand, by the fixed preference, the line hasn't
    /// kept for the shuffle, whose cost can be paid from cards the shuffle can spare
    /// (`spare_before_shuffle`), to be played first or kept.
    ///
    /// Played first, what it takes goes back into the deck with the hand unless it is played
    /// harmlessly (`answer_before_shuffle`), so it takes no card a way needs: a thinning search,
    /// proposed only at "All thinning" (`Thinning::searches`). Below it the search is kept. A
    /// search that takes a card a way needs is rule 2's (the searches' line), at every level.
    fn search_before_shuffle(&self, s: &Session, kept: &[Id]) -> Option<Command> {
        profile!("rules: search_before_shuffle");
        if !self.search.thinning.searches() {
            return None;
        }
        // Not built for pieces on the board yet: their draw groups don't count the cards a search
        // played before the shuffle would play.
        if self.board.is_some() {
            return None;
        }
        let state = s.state();
        let spare = self.spare_before_shuffle(s);
        let mut searches = self.searches(s);
        searches.sort_by(|a, b| a.preference.cmp(&b.preference));
        searches
            .into_iter()
            .filter(|h| matches!(h.command, Command::PlayCard { .. }) && !kept.contains(&h.card))
            // What a recovery takes would go into the deck with the hand: not built.
            .filter(|h| deck_only(&h.effects))
            .find(|h| {
                let spare: Vec<&Card> = spare
                    .iter()
                    .filter(|&&id| id != h.card)
                    .filter_map(|&id| self.search.cards.of_print(state.print_of(id)?))
                    .collect();
                costs_paid(h.script, &spare)
            })
            .map(|h| h.command)
    }

    /// Before the shuffle, a harmless play by taking nothing (`docs/solver.md`, "Taking
    /// nothing"): an Item in the hand with no cost whose effect only searches the deck for a
    /// kind of card (and shuffles it), when nothing it can find is useful (`useful_finds`) and
    /// it is no card a way needs. Played, it leaves the hand rather than going back into the
    /// deck with it, and its search takes nothing (or a card it can then play harmlessly,
    /// `answer_before_shuffle`, taking nothing one more option): Buddy-Buddy Poffin keeping the
    /// Bench room a card from the draw needs. By what the card does, never by its name.
    /// A harmless play: none at "No thinning" (`Thinning::harmless_plays`).
    fn search_finding_nothing(&self, s: &Session, needs: &[Need], kept: &[Id]) -> Option<Command> {
        profile!("rules: search_finding_nothing");
        if !self.search.thinning.harmless_plays() {
            return None;
        }
        let state = s.state();
        let legal = self.legal(s);
        let deck = self.deck_prints(s);
        let useful = self.useful_finds(s, needs);
        let required = self.search.required(s);
        state.players[self.search.player as usize]
            .hand
            .iter()
            .copied()
            .filter(|id| !kept.contains(id))
            .find_map(|id| {
                let print = state.print_of(id)?;
                let card = self.search.cards.of_print(print)?;
                let CardEffect::Item(script) = &cards::of(&card.id)?.effect else {
                    return None;
                };
                let command = Command::PlayCard { card: id };
                let only_searches = script.steps.iter().all(|e| {
                    matches!(
                        e,
                        Effect::Search {
                            from: Zone::Deck,
                            count,
                            ..
                        } if count.up_to
                    ) || matches!(e, Effect::ShuffleDeck)
                });
                let finds = |filter: &crate::engine::Filter| {
                    deck.iter().any(|(p, c)| filter.passes(c) && useful(p, c))
                };
                let finds_useful = script.steps.iter().any(|e| match e {
                    Effect::Search { filter, .. } => finds(filter),
                    _ => false,
                });
                (script.costs.is_empty()
                    && only_searches
                    && script.steps.iter().any(|e| matches!(e, Effect::Search { .. }))
                    && !finds_useful
                    && !useful(print, card)
                    && !self.search.needs.names(print, card)
                    && !required.card(card)
                    && legal.contains(&command))
                .then_some(command)
            })
    }

    /// The cards in the hand a discard before the shuffle may take: none the goal names, no
    /// out, nothing an out needs, no shuffle-and-draw Supporter. Every other card would only
    /// go back into the deck as a card that doesn't help.
    fn spare_before_shuffle(&self, s: &Session) -> Vec<Id> {
        profile!("rules: spare_before_shuffle");
        let state = s.state();
        let (outs, _) = self.outs_and_kinds(s);
        state.players[self.search.player as usize]
            .hand
            .iter()
            .copied()
            .filter(|&id| {
                let Some(print) = state.print_of(id) else {
                    return false;
                };
                let Some(card) = self.search.cards.of_print(print) else {
                    return false;
                };
                let shuffles = cards::of(&card.id).is_some_and(|def| {
                    matches!(&def.effect, CardEffect::Supporter(script) if shuffle_then_draw(script).is_some())
                });
                !shuffles
                    && !self.search.needs.names(print, card)
                    && outs.kind_of(print).is_none()
            })
            .collect()
    }

    /// Rule 3, thin before the shuffle: a legal free thin of a card in the hand, the same rule
    /// for every goal, read from the ways left (`Thin::thin_play`, its coupling argument and
    /// Bench room condition in `thin.rs`). None when the decklist reads the hand's or the
    /// deck's size, and at "No thinning".
    fn harmless_play(&self, s: &Session) -> Option<Command> {
        profile!("rules: harmless_play");
        if !self.search.thinning.harmless_plays() {
            return None;
        }
        self.search.free_thins.as_ref()?;
        let ways = self.ways_left(s);
        let required = self.search.required(s);
        self.legal(s)
            .into_iter()
            .find(|command| self.free_thin(s, &ways, command, &required))
    }

    /// What the ways left read at `s`, for the free thins: with pieces on the board, the cards
    /// their ways read and the Bench spots they could use after the draw.
    fn ways_left<'w>(&'w self, s: &'w Session) -> WaysLeft<'w, 'w> {
        WaysLeft {
            costs: Some(Box::new(move |command: &Command| self.thin_costs(s, command))),
            needs: &self.search.needs,
            board: self.board.is_some().then(|| BoardWays {
                tracked: self.pieces_tracked(s),
                spots: self.spots_wanted(s),
                stadium_part: self
                    .board
                    .iter()
                    .flat_map(|b| &b.alternatives)
                    .any(|a| a.stadium.is_some()),
            }),
        }
    }

    /// Whether the command is a free thin at `s` (`Thin::thin_play`).
    fn free_thin(&self, s: &Session, ways: &WaysLeft, command: &Command, required: &Required) -> bool {
        self.thin_kind(s, ways, command, required) == Some(ThinPlay::Free)
    }

    /// How the line rules play the command as a thin at `s`, if they do (`Thin::thin_play`).
    fn thin_kind(
        &self,
        s: &Session,
        ways: &WaysLeft,
        command: &Command,
        required: &Required,
    ) -> Option<ThinPlay> {
        self.search.free_thins.as_ref().and_then(|thin| {
            thin.thin_play(
                self.search.cards,
                ways,
                s.state(),
                self.search.player,
                command,
                required,
            )
        })
    }

    /// Rule 3, a **costly thin** before the shuffle (#121): a legal play of a card in the hand
    /// no way left wants that takes or worsens something a way could use (`ThinPlay::Costly`),
    /// its card not kept. Never one that leaves the goal no way (`no_way_after`). None at "No
    /// thinning", as the free thins.
    fn costly_thin(&self, s: &Session, kept: &[Id]) -> Option<Command> {
        profile!("rules: costly_thin");
        if !self.search.thinning.harmless_plays() {
            return None;
        }
        self.search.free_thins.as_ref()?;
        let ways = self.ways_left(s);
        let required = self.search.required(s);
        self.legal(s).into_iter().find(|command| {
            command_card(command).is_some_and(|card| !kept.contains(&card))
                && self.thin_kind(s, &ways, command, &required) == Some(ThinPlay::Costly)
                && !self.no_way_after(s, command)
        })
    }

    /// The prints of the decklist that are outs by searching (`OutKind::Search`).
    fn searching_outs(&self, s: &Session) -> Vec<Print> {
        profile!("rules: searching_outs");
        let (_, kinds) = self.outs_and_kinds(s);
        kinds
            .into_iter()
            .filter(|(_, kind)| *kind == OutKind::Search)
            .map(|(print, _)| print)
            .collect()
    }

    fn outs_and_kinds(&self, s: &Session) -> (Outs, Vec<(Print, OutKind)>) {
        let at = s as *const Session as usize;
        if let Some(found) = self
            .kept_at
            .borrow()
            .iter()
            .rev()
            .find(|k| k.at == at)
            .and_then(|k| k.outs.clone())
        {
            return found;
        }
        let found = self.work_out_outs(s);
        if let Some(k) = self.kept_at.borrow_mut().iter_mut().rev().find(|k| k.at == at) {
            k.outs = Some(found.clone());
        }
        found
    }

    /// The commands the engine allows now (`Session::legal_commands`, the allowed ones).
    fn legal(&self, s: &Session) -> Vec<Command> {
        profile!("rules: legal commands");
        let at = s as *const Session as usize;
        if let Some(found) = self
            .kept_at
            .borrow()
            .iter()
            .rev()
            .find(|k| k.at == at)
            .and_then(|k| k.legal.clone())
        {
            return found;
        }
        profile!("rules: legal commands, worked out");
        let found: Vec<Command> = s
            .legal_commands()
            .into_iter()
            .filter(|(_, ok)| ok.is_ok())
            .map(|(c, _)| c)
            .collect();
        if let Some(k) = self.kept_at.borrow_mut().iter_mut().rev().find(|k| k.at == at) {
            k.legal = Some(found.clone());
        }
        found
    }

    /// Runs `f` with what it works out at `s` kept while it runs (`outs_and_kinds`, `legal`):
    /// `s` is borrowed, so it stays where it is and unchanged until `f` returns.
    fn keeping<T>(&self, s: &Session, f: impl FnOnce() -> T) -> T {
        self.kept_at.borrow_mut().push(Kept {
            at: s as *const Session as usize,
            outs: None,
            legal: None,
        });
        let out = f();
        self.kept_at.borrow_mut().pop();
        out
    }

    fn work_out_outs(&self, s: &Session) -> (Outs, Vec<(Print, OutKind)>) {
        profile!("rules: outs worked out");
        let player = self.search.player;
        let decklist = s.record().start.players[player as usize].deck.contents.as_ref();
        outs_and_kinds(
            self.search.cards,
            &self.search.needs,
            s.state(),
            player,
            decklist,
            self.search.speed_ups.ability_copies,
        )
    }

    /// The cards of the needs still short in the hand.
    fn missing<'g>(&self, s: &Session, needs: &[Need<'g>]) -> Vec<&'g CardGroup> {
        profile!("rules: missing");
        let state = s.state();
        let hand = &state.players[self.search.player as usize].hand;
        needs
            .iter()
            .filter(|need| {
                let have = hand
                    .iter()
                    .filter(|&&id| self.search.in_group(need.cards, state, id))
                    .count();
                (have as u32) < need.count
            })
            .map(|need| need.cards)
            .collect()
    }

    /// The prints in the deck, with their cards (`known_deck`).
    fn deck_prints(&self, s: &Session) -> Vec<(Print, &Card)> {
        profile!("rules: deck_prints");
        let of = |contents: &crate::game::record::Contents| {
            contents
                .iter()
                .filter(|(_, n)| *n > 0)
                .filter_map(|(print, _)| Some((print.clone(), self.search.cards.of_print(print)?)))
                .collect()
        };
        let player = self.search.player;
        match &s.state().players[player as usize].deck.contents {
            Some(contents) => of(contents),
            None => of(&known_deck(s, player)),
        }
    }

    /// The deck's and the discard pile's cards, for the searches into the hand (`Pools`).
    fn pools(&self, s: &Session) -> Pools<'_> {
        profile!("rules: pools");
        let state = s.state();
        let mut discard: Vec<(Print, &Card)> = Vec::new();
        for &id in &state.players[self.search.player as usize].discard {
            let Some(print) = state.print_of(id) else { continue };
            if discard.iter().any(|(p, _)| p == print) {
                continue;
            }
            if let Some(card) = self.search.cards.of_print(print) {
                discard.push((print.to_string(), card));
            }
        }
        Pools {
            deck: self.deck_prints(s),
            discard,
        }
    }

    /// The searches into the hand the player can make now: an Item or Supporter in the hand,
    /// a Basic Pokémon in the hand whose Ability searches when it's benched, a Pokémon in play
    /// whose Ability searches.
    fn searches(&self, s: &Session) -> Vec<HandSearch> {
        profile!("rules: searches");
        let state = s.state();
        let player = self.search.player;
        let me = &state.players[player as usize];
        let supporter_played = supporter_played_this_turn(state, self.search.cards, player);
        let legal = self.legal(s);
        let card_of = |id: Id| state.print_of(id).and_then(|p| self.search.cards.of_print(p));
        let mut candidates: Vec<(Command, &'static Script, Id)> = Vec::new();
        for &id in &me.hand {
            let Some(card) = card_of(id) else { continue };
            let Some(def) = cards::of(&card.id) else { continue };
            match &def.effect {
                CardEffect::Item(_) | CardEffect::Supporter(_) => {
                    if let Some(script) = usable_script(card, supporter_played, &[]) {
                        candidates.push((Command::PlayCard { card: id }, script, id));
                    }
                }
                CardEffect::Pokemon(pokemon) => {
                    if let Some(ability) = &pokemon.ability
                        && ability.trigger == Some(Trigger::PlayedFromHandToBench)
                    {
                        candidates.push((Command::PlayBasic { card: id }, &ability.script, id));
                    }
                }
                CardEffect::Energy(_) | CardEffect::Tool | CardEffect::Stadium => {}
            }
        }
        let usable = usable_in_play(self.search.cards, state, player);
        for pk in me.active.iter().chain(&me.bench) {
            let Some(card) = pk.stack.last().and_then(|&id| card_of(id)) else {
                continue;
            };
            if let Some(CardEffect::Pokemon(pokemon)) = cards::of(&card.id).map(|d| &d.effect)
                && let Some(ability) = &pokemon.ability
                && ability.trigger.is_none()
                && usable.iter().any(|u| std::ptr::eq(*u, &ability.script))
            {
                candidates.push((
                    Command::UseAbility { pokemon: pk.stack[0] },
                    &ability.script,
                    pk.stack[0],
                ));
            }
        }
        // The preference reads only the decklist and the search's print, never the deck or the
        // hand's order: two hands of a draw group get the same line (`docs/solver.md`, "Draw
        // groups").
        let list: Vec<&Card> = s.record().start.players[player as usize]
            .deck
            .contents
            .iter()
            .flatten()
            .filter_map(|(print, _)| self.search.cards.of_print(print))
            .collect();
        candidates
            .into_iter()
            .enumerate()
            .filter(|(_, (command, _, _))| legal.contains(command))
            .filter(|(_, (_, script, _))| all_classified(script))
            .filter_map(|(i, (command, script, id))| {
                let effects = searches_into_hand(script);
                if effects.is_empty() {
                    return None;
                }
                let breadth = list.iter().filter(|c| effects_pass(&effects, c)).count() as u32;
                let print = state.print_of(id).unwrap_or_default().to_string();
                Some(HandSearch {
                    command,
                    card: id,
                    script,
                    effects,
                    preference: (!script.costs.is_empty(), breadth, print, i),
                })
            })
            .collect()
    }

    /// Rule 6, costs by count: the cards a discard may take when a search is played for
    /// `target` (none: for a searching out). Spare is every card in the hand but what the line
    /// still needs: the goal cards each part counts (up to its number), a search for another
    /// missing part (or for a searching out, when another part has no search of its own), and
    /// what an out or an Ability still to use needs. Discarding a card the line never uses
    /// changes nothing it does, so its odds stand.
    fn spare(&self, s: &Session, needs: &[Need], target: Option<&CardGroup>) -> Vec<Id> {
        profile!("rules: spare");
        let state = s.state();
        let (outs, _) = self.outs_and_kinds(s);
        self.spare_with_requirements(s, needs, target)
            .into_iter()
            .filter(|&id| {
                state
                    .print_of(id)
                    .is_none_or(|print| outs.kind_of(print) != Some(OutKind::Requirement))
            })
            .collect()
    }

    /// `spare`, with requirement cards counted spare too: what a drawing Ability's cost
    /// may take (the Basic Fighting Energy Lunar Cycle discards).
    fn spare_with_requirements(&self, s: &Session, needs: &[Need], target: Option<&CardGroup>) -> Vec<Id> {
        profile!("rules: spare_with_requirements");
        let state = s.state();
        let hand = &state.players[self.search.player as usize].hand;
        let mut kept: Vec<Id> = Vec::new();
        for need in needs {
            let counted = hand
                .iter()
                .filter(|&&id| self.search.in_group(need.cards, state, id))
                .take(need.count as usize);
            kept.extend(counted);
        }
        let others: Vec<&CardGroup> = self
            .missing(s, needs)
            .into_iter()
            .filter(|g| Some(*g) != target)
            .collect();
        let pools = self.pools(s);
        let searches = self.searches_in_hand(s);
        let finds = |effects: &[&Effect], wanted: &dyn Fn(&str, &Card) -> bool| pools.finds(effects, wanted);
        let unfound = others.iter().any(|g| {
            !searches
                .iter()
                .any(|(_, e)| finds(e, &|print, card| names(g, print, card)))
        });
        let searching_outs = if unfound || target.is_none() {
            self.searching_outs(s)
        } else {
            Vec::new()
        };
        for (id, effect) in &searches {
            let for_a_part = others
                .iter()
                .any(|g| finds(effect, &|print, card| names(g, print, card)));
            let for_an_out = finds(effect, &|print, _| searching_outs.iter().any(|p| p == print));
            if for_a_part || for_an_out {
                kept.push(*id);
            }
        }
        hand.iter().copied().filter(|id| !kept.contains(id)).collect()
    }

    /// The cards in the hand with a search into the hand the rules could use (a Trainer's, or
    /// a Pokémon's Ability that searches when it's benched), and that search.
    fn searches_in_hand(&self, s: &Session) -> Vec<(Id, Vec<&'static Effect>)> {
        profile!("rules: searches_in_hand");
        let state = s.state();
        let player = self.search.player;
        let supporter_played = supporter_played_this_turn(state, self.search.cards, player);
        state.players[player as usize]
            .hand
            .iter()
            .filter_map(|&id| {
                let card = self.search.cards.of_print(state.print_of(id)?)?;
                let script = match &cards::of(&card.id)?.effect {
                    CardEffect::Item(_) | CardEffect::Supporter(_) => {
                        usable_script(card, supporter_played, &[])?
                    }
                    CardEffect::Pokemon(pokemon) => {
                        let ability = pokemon.ability.as_ref()?;
                        (ability.trigger == Some(Trigger::PlayedFromHandToBench))
                            .then_some(&ability.script)?
                    }
                    CardEffect::Energy(_) | CardEffect::Tool | CardEffect::Stadium => return None,
                };
                let effects = searches_into_hand(script);
                (!effects.is_empty()).then_some((id, effects))
            })
            .collect()
    }

    /// Whether the search's costs can be paid by the discard choice (`discard_choice`, for
    /// `target`): only discards from the hand are paid by the rules.
    fn has_room(&self, s: &Session, needs: &[Need], search: &HandSearch, target: Option<&CardGroup>) -> bool {
        self.pays(s, needs, target, false, Some(search.card), search.script)
    }

    /// Whether the discard choice pays every cost of the script, `played` being the card
    /// played (or the Pokémon whose Ability it is): only discards from the hand are paid by
    /// the rules.
    fn pays(
        &self,
        s: &Session,
        needs: &[Need],
        target: Option<&CardGroup>,
        requirements: bool,
        played: Option<Id>,
        script: &Script,
    ) -> bool {
        profile!("rules: pays");
        let state = s.state();
        script.costs.iter().all(|cost| match cost.facts().discard {
            Some(d) if d.from == Zone::Hand => {
                let passes = |id: Id| {
                    Some(id) != played
                        && state
                            .print_of(id)
                            .and_then(|print| self.search.cards.of_print(print))
                            .is_some_and(|card| d.filter.passes(card))
                };
                let count = d.count.least(false) as usize;
                let cost = Cost {
                    target,
                    requirements,
                    played,
                };
                self.discard_choice(s, needs, &cost, count, &passes).is_some()
            }
            _ => false,
        })
    }

    /// The one discard choice for a cost that discards `count` cards by count (`docs/solver.md`,
    /// "One model", "Discards by count"), from the cards in the hand `eligible` passes (`cost`
    /// says what for): spare
    /// cards first (`spare`, or `spare_with_requirements` for a drawing Ability's cost), cards
    /// no way left reads, then copies past what the ways left can use, then cards only another
    /// alternative's ways need; when those run out, one fixed pick of a card the line needs
    /// with a way back this turn (`ways_back`), the one with the most, its ways back kept.
    /// None: the cost can't be paid without losing what the line needs, so the play isn't
    /// proposed. A wrong pick only misses a line: the line's odds are played out either way.
    fn discard_choice(
        &self,
        s: &Session,
        needs: &[Need],
        cost: &Cost,
        count: usize,
        eligible: &dyn Fn(Id) -> bool,
    ) -> Option<Vec<Id>> {
        profile!("rules: discard_choice");
        let Cost {
            target,
            requirements,
            played,
        } = *cost;
        let state = s.state();
        let hand = &state.players[self.search.player as usize].hand;
        let spare = if requirements {
            self.spare_with_requirements(s, needs, target)
        } else {
            self.spare(s, needs, target)
        };
        let mut ranked: Vec<Id> = spare.iter().copied().filter(|&id| eligible(id)).collect();
        ranked.sort_by_key(|&id| self.discard_rank(s, needs, id));
        if ranked.len() >= count {
            ranked.truncate(count);
            return Some(ranked);
        }
        let deck = self.deck_prints(s);
        let searches = self.searches_in_hand(s);
        let (pick, back) = hand
            .iter()
            .copied()
            .filter(|&id| !spare.contains(&id) && Some(id) != played && eligible(id))
            .map(|id| (id, self.ways_back(s, id, played, &deck, &searches)))
            .filter(|(_, back)| !back.is_empty())
            .fold(None::<(Id, Vec<Id>)>, |best, (id, back)| match &best {
                Some((_, most)) if most.len() >= back.len() => best,
                _ => Some((id, back)),
            })?;
        ranked.retain(|id| !back.contains(id));
        if ranked.len() + 1 < count {
            return None;
        }
        ranked.truncate(count - 1);
        ranked.push(pick);
        Some(ranked)
    }

    /// A spare card's place in the discard choice: 0, no way of any alternative reads it; 1, a
    /// copy past what the line's ways can use; 2, a card only another alternative's ways need.
    fn discard_rank(&self, s: &Session, needs: &[Need], id: Id) -> u8 {
        let state = s.state();
        if needs
            .iter()
            .any(|need| self.search.in_group(need.cards, state, id))
        {
            return 1;
        }
        let Some(print) = state.print_of(id) else { return 0 };
        let Some(card) = self.search.cards.of_print(print) else {
            return 0;
        };
        if self.search.needs.names(print, card) || self.board_ways_name(print, card) {
            2
        } else {
            0
        }
    }

    /// The card's ways back this turn, if it is discarded: the cards in the hand but `played`
    /// (the card being played still sits there when its cost is checked) with a search
    /// that finds another copy in the deck, and those that take it back from the discard pile.
    fn ways_back(
        &self,
        s: &Session,
        id: Id,
        played: Option<Id>,
        deck: &[(Print, &Card)],
        searches: &[(Id, Vec<&'static Effect>)],
    ) -> Vec<Id> {
        profile!("rules: ways_back");
        let state = s.state();
        let Some(print) = state.print_of(id) else {
            return Vec::new();
        };
        let Some(card) = self.search.cards.of_print(print) else {
            return Vec::new();
        };
        let in_deck = deck.iter().any(|(p, _)| p == print);
        let supporter_played = supporter_played_this_turn(state, self.search.cards, self.search.player);
        let mut back: Vec<Id> = searches
            .iter()
            .filter(|(w, effects)| {
                *w != id
                    && Some(*w) != played
                    && in_deck
                    && effects.iter().any(|e| deck_only(&[*e]) && effect_passes(e, card))
            })
            .map(|(w, _)| *w)
            .collect();
        for &w in &state.players[self.search.player as usize].hand {
            if w == id || Some(w) == played || back.contains(&w) {
                continue;
            }
            let recovers = state
                .print_of(w)
                .and_then(|p| self.search.cards.of_print(p))
                .and_then(|other| usable_script(other, supporter_played, &[]))
                .is_some_and(|script| {
                    script.steps.iter().any(|e| {
                        e.facts().search.is_some_and(|f| {
                            f.from == Zone::Discard && f.to == Zone::Hand && f.filter.passes(card)
                        })
                    })
                });
            if recovers {
                back.push(w);
            }
        }
        back
    }

    /// The player's answer to a choice, by the rules: a search takes the missing goal cards,
    /// a discard takes spare cards.
    fn answer(&self, s: &Session, choice: &crate::engine::Choice, needs: &[Need]) -> Vec<Pick> {
        profile!("rules: answer a choice");
        // Which Pokémon a Tool goes onto (or Rare Candy evolves), which Benched Pokémon
        // Switch brings in or is promoted (after Run Away Draw takes the Active), or which
        // mode of a "Choose 1" card runs (Kieran's: a switch or more damage), doesn't change an
        // In hand goal: the first that may. A card whose modes move cards will need its mode
        // picked by the effect the rule played it for.
        if matches!(
            choice.kind,
            ChoiceKind::InPlay | ChoiceKind::Benched | ChoiceKind::Promote | ChoiceKind::Mode
        ) {
            return choice.options.iter().take(choice.min as usize).cloned().collect();
        }
        // A search played for a requirement (#122) takes a card of it.
        if choice.kind == ChoiceKind::Search
            && let Some(group) = self.requirement.borrow_mut().take()
        {
            let pick = choice.options.iter().find(|o| {
                self.option_card(s, o)
                    .is_some_and(|(print, card)| names(&group, print, card))
            });
            if let Some(pick) = pick {
                return vec![pick.clone()];
            }
        }
        if self.thinning.get() {
            return self.answer_thinning(s, choice, needs);
        }
        if self.before_shuffle.get() {
            return self.answer_before_shuffle(s, choice);
        }
        if choice.kind == ChoiceKind::Discard {
            let target = self.target.borrow();
            let requirements = self.paying_for_a_draw.get();
            let target = if requirements { None } else { target.as_ref() };
            return self.discard_picks(s, choice, needs, target, requirements);
        }
        if choice.kind == ChoiceKind::May {
            return choice.options.clone();
        }
        // The part the search was chosen for first, then the other missing ones.
        let mut missing = self.missing(s, needs);
        if let Some(target) = self.target.borrow().as_ref()
            && let Some(i) = missing.iter().position(|g| *g == target)
        {
            let first = missing.remove(i);
            missing.insert(0, first);
        }
        // Each missing part takes as many copies as it is short; each option is one copy.
        let state = s.state();
        let hand = &state.players[self.search.player as usize].hand;
        let mut taken = vec![false; choice.options.len()];
        let mut picks = Vec::new();
        for group in &missing {
            let at_least = needs
                .iter()
                .find(|need| need.cards == *group)
                .map_or(0, |need| need.count);
            let have = hand
                .iter()
                .filter(|&&id| self.search.in_group(group, state, id))
                .count() as u32;
            let mut short = at_least.saturating_sub(have);
            for (i, option) in choice.options.iter().enumerate() {
                if short == 0 || picks.len() as u32 >= choice.max {
                    break;
                }
                let Some((print, card)) = self.option_card(s, option) else {
                    continue;
                };
                if !taken[i] && names(group, print, card) {
                    taken[i] = true;
                    picks.push(option.clone());
                    short -= 1;
                }
            }
        }
        if picks.is_empty() && choice.max > 0 {
            // A shuffle-and-draw Supporter, the one that draws the most (rule 7).
            let supporter = choice
                .options
                .iter()
                .filter_map(|o| match o {
                    Pick::Print(print) => Some((o, self.draws_of(s, print)?)),
                    _ => None,
                })
                .fold(None::<(&Pick, (u32, u32))>, |best, (o, draws)| match best {
                    Some((_, most)) if most >= draws => best,
                    _ => Some((o, draws)),
                });
            if let Some((option, _)) = supporter
                && !supporter_played_this_turn(state, self.search.cards, self.search.player)
            {
                return vec![option.clone()];
            }
            picks.extend(self.out_picks(s, choice).into_iter().take(1));
        }
        picks
    }
}

impl Rules<'_, '_> {
    /// A choice of a search played before the shuffle (rule 3): its discard takes cards the
    /// shuffle can spare; its search takes a card it can then play harmlessly (thinned), else
    /// as few as it may, since what it finds goes back into the deck. Taking a card to thin is
    /// a thinning search: below "All thinning" it takes as few as it may, reading no class of
    /// the deck.
    fn answer_before_shuffle(&self, s: &Session, choice: &crate::engine::Choice) -> Vec<Pick> {
        profile!("rules: answer_before_shuffle");
        let min = choice.min as usize;
        if choice.kind == ChoiceKind::Discard {
            let spare = self.spare_before_shuffle(s);
            return choice
                .options
                .iter()
                .filter(|o| matches!(o, Pick::Card(id) if spare.contains(id)))
                .take(min)
                .cloned()
                .collect();
        }
        if choice.kind == ChoiceKind::Search && choice.max > 0 && self.search.thinning.searches() {
            let thinned = choice.options.iter().find(|option| {
                let mut after = s.clone();
                if after.answer(std::slice::from_ref(*option)).is_err() {
                    return false;
                }
                let before = &s.state().players[self.search.player as usize].hand;
                let new = after.state().players[self.search.player as usize]
                    .hand
                    .iter()
                    .copied()
                    .find(|id| !before.contains(id));
                matches!(after.pause(), Pause::Commands(_))
                    && new.is_some_and(|card| {
                        let bench = Command::PlayBasic { card };
                        self.free_thin(
                            &after,
                            &self.ways_left(&after),
                            &bench,
                            &self.search.required(&after),
                        ) && after
                            .legal_commands()
                            .iter()
                            .any(|(c, ok)| *c == bench && ok.is_ok())
                    })
            });
            if let Some(option) = thinned {
                return vec![option.clone()];
            }
        }
        choice.options.iter().take(min).cloned().collect()
    }
}

/// A play toward a requirement of a way (`Rules::requirement_play`).
enum RequirementPlay {
    /// Its Basic benched from the hand.
    Bench(Command),
    /// A search for it, and the requirement its choice takes.
    Search(Command, CardGroup),
}

/// What a discard by count pays for (`Rules::discard_choice`): the part the search is played
/// for, whether requirement cards count spare (a drawing Ability's cost), and the card played
/// (or the Pokémon whose Ability it is).
#[derive(Clone, Copy)]
struct Cost<'a> {
    target: Option<&'a CardGroup>,
    requirements: bool,
    played: Option<Id>,
}

/// Rule 5's order between rule 2's next search and a drawing Ability (`search_or_draw`).
enum Order {
    SearchFirst(Command),
    DrawFirst,
    /// Neither order is provably better: each search is one more option.
    Both(Vec<Command>),
}

/// A search the player can make: the command that makes it, its search, and its place in the
/// fixed preference (a cost first, then how many of the decklist's prints its filter passes,
/// then its print, then its place in the hand).
struct HandSearch {
    command: Command,
    /// The card played, or the Pokémon whose Ability it is.
    card: Id,
    script: &'static Script,
    /// Its searches into the hand (Hilda's two, Dawn's three; Night Stretcher's of the
    /// discard pile).
    effects: Vec<&'static Effect>,
    preference: (bool, u32, String, usize),
}

impl HandSearch {
    fn filter_passes(&self, card: &Card) -> bool {
        effects_pass(&self.effects, card)
    }
}

/// Whether any of the searches finds the card.
fn effects_pass(effects: &[&Effect], card: &Card) -> bool {
    effects.iter().any(|effect| effect_passes(effect, card))
}

fn effect_passes(effect: &Effect, card: &Card) -> bool {
    effect
        .facts()
        .search
        .is_some_and(|search| search.filter.passes(card))
}

/// Whether the script's costs can all be paid from `spare`: only discards from the hand are
/// paid by the rules.
fn costs_paid(script: &Script, spare: &[&Card]) -> bool {
    script.costs.iter().all(|cost| match cost.facts().discard {
        Some(d) if d.from == Zone::Hand => {
            spare.iter().filter(|c| d.filter.passes(c)).count() as u32 >= d.count.least(false)
        }
        _ => false,
    })
}

/// The script's searches into the hand, in order: of the deck, and of the discard pile (a
/// recovery: Night Stretcher, ticket M6b 28).
fn searches_into_hand(script: &'static Script) -> Vec<&'static Effect> {
    script
        .steps
        .iter()
        .filter(|e| {
            e.facts().search.is_some_and(|search| {
                matches!(search.from, Zone::Deck | Zone::Discard) && search.to == Zone::Hand
            })
        })
        .collect()
}

/// Whether every one of the searches is of the deck.
fn deck_only(effects: &[&Effect]) -> bool {
    effects
        .iter()
        .all(|e| e.facts().search.is_some_and(|search| search.from == Zone::Deck))
}

/// The cards a search into the hand can find, by where it searches: the deck as the player knew
/// it, and the discard pile, which is public (no chance step: the card is there or not).
struct Pools<'a> {
    deck: Vec<(Print, &'a Card)>,
    discard: Vec<(Print, &'a Card)>,
}

impl Pools<'_> {
    /// Whether one of the searches finds a card `wanted` passes where it searches.
    fn finds(&self, effects: &[&Effect], wanted: &dyn Fn(&str, &Card) -> bool) -> bool {
        profile!("rules: finds");
        effects.iter().any(|e| {
            e.facts().search.is_some_and(|search| {
                let pool = match search.from {
                    Zone::Deck => &self.deck,
                    Zone::Discard => &self.discard,
                    _ => return false,
                };
                pool.iter()
                    .any(|(print, card)| search.filter.passes(card) && wanted(print, card))
            })
        })
    }
}

/// The deck's pool as the player knew it, from their first deck search: its contents, or,
/// when the record doesn't name some prizes (a Live import), every unseen card, those prizes
/// counted as in the deck (`docs/engine.md`, "Draws from an unknown deck"), as the engine's
/// draws and searches count them.
pub(super) fn known_deck(s: &Session, player: crate::game::Player) -> crate::game::record::Contents {
    profile!("rules: known_deck");
    let state = s.state();
    if let Some(contents) = &state.players[player as usize].deck.contents {
        return contents.clone();
    }
    s.record().start.players[player as usize]
        .deck
        .contents
        .as_ref()
        .map(|decklist| after_deck_search(decklist, state, state, player).known_in_deck)
        .unwrap_or_default()
}

/// What the ways left need for each of the goal's alternatives (`pieces.rs`): the goal's parts
/// declare the pieces, and the rules read only these. None when a part's pieces aren't on the
/// model yet.
fn alternatives(goal: &Goal) -> Vec<Vec<Need<'_>>> {
    pieces::alternatives(goal)
        .unwrap_or_default()
        .iter()
        .map(|alternative| pieces::needs(alternative))
        .collect()
}

/// The line tree of a line's steps, ending in `end`: each step at the odds after it.
/// The name of two entries that differ only by one goal card for another drawn as often, as
/// one ("Riolu or Solrock"); `None` when they differ otherwise.
fn one_goal_card_apart(
    a: &[GroupCards],
    b: &[GroupCards],
    goal_card: &dyn Fn(&Print) -> bool,
) -> Option<Vec<GroupCards>> {
    if a.len() != b.len() {
        return None;
    }
    let only_a: Vec<&GroupCards> = a.iter().filter(|g| !b.contains(g)).collect();
    let only_b: Vec<&GroupCards> = b.iter().filter(|g| !a.contains(g)).collect();
    let ([x], [y]) = (only_a.as_slice(), only_b.as_slice()) else {
        return None;
    };
    let goal_cards = |g: &GroupCards| !g.search && !g.thinnable && g.prints.iter().all(goal_card);
    if x.count != y.count || !goal_cards(x) || !goal_cards(y) {
        return None;
    }
    let mut prints = x.prints.clone();
    prints.extend(y.prints.iter().filter(|p| !x.prints.contains(p)).cloned());
    let either = GroupCards {
        count: x.count,
        prints,
        search: false,
        one_of: true,
        thinnable: false,
    };
    Some(
        a.iter()
            .map(|g| if g == *x { either.clone() } else { g.clone() })
            .collect(),
    )
}

/// A draw answered from the table of draw values: its odds, no outcomes (`reaches_unexpanded`).
/// Whether a play's own choices, up to its line's next command or draw, take nothing at a
/// search (`OptionPlay::TakeNothing`): a search card played that way thins nothing.
fn takes_nothing(mut step: &LineStep) -> bool {
    loop {
        match step {
            LineStep::Choice { picks, .. } if picks.is_empty() => return true,
            LineStep::Choice { next, .. } => step = next,
            LineStep::Options { options, .. } => {
                if options[0].play == OptionPlay::TakeNothing {
                    return true;
                }
                step = &options[0].line;
            }
            LineStep::Command { .. } | LineStep::Chance { .. } | LineStep::End { .. } => return false,
        }
    }
}

fn unexpanded(odds: f64) -> LineStep {
    LineStep::Chance {
        odds,
        kind: ChanceStep::Draw,
        outcomes: Vec::new(),
        no_way: None,
        report: Annex::default(),
    }
}

/// Whether a line reaches a draw answered from the table before any other draw.
fn reaches_unexpanded(step: &LineStep) -> bool {
    match step {
        LineStep::Command { next, .. } | LineStep::Choice { next, .. } => reaches_unexpanded(next),
        LineStep::Options { options, .. } => options.iter().any(|o| reaches_unexpanded(&o.line)),
        LineStep::Chance { outcomes, no_way, .. } => outcomes.is_empty() && no_way.is_none(),
        LineStep::End { .. } => false,
    }
}

/// The trace's words (`trace.rs`): cards by name, each with its print.
#[cfg(feature = "trace")]
impl Rules<'_, '_> {
    fn trace_prints<'p>(&self, prints: impl Iterator<Item = &'p Print>) -> String {
        let names: Vec<String> = prints
            .map(|p| match self.search.cards.of_print(p) {
                Some(card) => format!("{} ({p})", card.name),
                None => p.clone(),
            })
            .collect();
        format!("[{}]", names.join(", "))
    }

    /// The harmless stack: the prints each earlier draw counted together, outermost first.
    fn trace_stack(&self) -> String {
        let stack = self.harmless.borrow();
        if stack.is_empty() {
            return "empty".to_string();
        }
        stack
            .iter()
            .map(|prints| self.trace_prints(prints.iter()))
            .collect::<Vec<_>>()
            .join(" / ")
    }

    /// A draw group's name: each entry's count and cards.
    fn trace_group(&self, name: &[GroupCards]) -> String {
        let entries: Vec<String> = name
            .iter()
            .map(|cards| {
                let what = if cards.search { " searches for" } else { "" };
                let one_of = if cards.one_of { " one of" } else { "" };
                format!(
                    "{}{what}{one_of} {}",
                    cards.count,
                    self.trace_prints(cards.prints.iter())
                )
            })
            .collect();
        if entries.is_empty() {
            "no outs".to_string()
        } else {
            entries.join(", ")
        }
    }
}

/// The options' step, or the one line left when skips dropped the others (ADR 0007) or when
/// options that read alike collapsed into one (#69).
pub(super) fn one_or_options(s: &Session, lines: Vec<(OptionPlay, Print, LineStep)>) -> LineStep {
    let mut options = alike_collapsed(s, lines);
    if options.len() == 1 {
        return options.remove(0).2;
    }
    options_step(options)
}

/// Options that read alike (the same play of the same print: "Retreat into Mega Lucario ex"
/// for either of two on the Bench) collapsed into the one with the best odds, the first of
/// equals (#69, `docs/ux-guidelines.md`). When their odds differ, the kept one names its
/// target, so the player knows which copy is best.
fn alike_collapsed(
    s: &Session,
    lines: Vec<(OptionPlay, Print, LineStep)>,
) -> Vec<(OptionPlay, Print, LineStep, Option<OptionTarget>)> {
    let mut kept: Vec<(OptionPlay, Print, LineStep, bool)> = Vec::new();
    for (play, print, line) in lines {
        match kept.iter_mut().find(|(p, q, _, _)| *p == play && *q == print) {
            None => kept.push((play, print, line, false)),
            Some(alike) => {
                let (best, other) = (alike.2.odds(), line.odds());
                alike.3 |= (best - other).abs() > 1e-12;
                if other > best {
                    alike.2 = line;
                }
            }
        }
    }
    kept.into_iter()
        .map(|(play, print, line, differ)| {
            let target = if differ {
                option_target(s, play, &line)
            } else {
                None
            };
            (play, print, line, target)
        })
        .collect()
}

/// The Pokémon in play the option's first play is onto or from: the Benched Pokémon retreated
/// into, the Pokémon an Energy is attached to or evolved, the one whose Ability is used.
fn option_target(s: &Session, play: OptionPlay, line: &LineStep) -> Option<OptionTarget> {
    if matches!(
        play,
        OptionPlay::Keep | OptionPlay::KeepAbility | OptionPlay::KeepAttach
    ) {
        return None;
    }
    let LineStep::Command { command, .. } = line else {
        return None;
    };
    let id = match command {
        Command::Retreat { to } => *to,
        Command::AttachEnergy { onto, .. } | Command::Evolve { onto, .. } => *onto,
        Command::UseAbility { pokemon } => *pokemon,
        _ => return None,
    };
    let state = s.state();
    state.players.iter().find_map(|p| {
        let spots = p.active.iter().map(|pk| (Slot::Active, pk));
        let bench = p
            .bench
            .iter()
            .enumerate()
            .map(|(i, pk)| (Slot::Bench(i as u8 + 1), pk));
        spots
            .chain(bench)
            .find(|(_, pk)| pk.stack.contains(&id))
            .map(|(slot, pk)| OptionTarget {
                print: pk
                    .stack
                    .last()
                    .and_then(|&top| state.print_of(top))
                    .unwrap_or_default()
                    .to_string(),
                slot,
            })
    })
}

/// A decision's options as a step: each with its line and odds, the best first (the first of
/// equals stays first).
fn options_step(lines: Vec<(OptionPlay, Print, LineStep, Option<OptionTarget>)>) -> LineStep {
    let steps = own_steps(&lines);
    let mut options: Vec<LineOption> = lines
        .into_iter()
        .zip(steps)
        .map(|((play, print, line, target), steps)| LineOption {
            steps,
            play,
            print,
            odds: line.odds(),
            target,
            line: Box::new(line),
        })
        .collect();
    options.sort_by(|a, b| b.odds.total_cmp(&a.odds));
    // On a tie, taking nothing comes first: the player picks what helps later in the game,
    // outside the goal (`docs/solver.md`, "Taking nothing"). Equal within float noise.
    if let Some(i) = options.iter().position(|o| o.play == OptionPlay::TakeNothing)
        && options[0].odds - options[i].odds <= 1e-12
    {
        let nothing = options.remove(i);
        options.insert(0, nothing);
    }
    LineStep::Options {
        odds: options[0].odds,
        options,
    }
}

/// How many steps at the start of each option's line are its own (`LineOption::steps`; owner,
/// 2026-12-04): the plays made only because that option was picked, up to the first command
/// another option's line also plays (where the lines rejoin), or its next decision or draw.
/// Ultra Ball played: its play, its choices and benching what it found, up to Lillie's
/// Determination, which the kept line plays too.
fn own_steps(lines: &[(OptionPlay, Print, LineStep, Option<OptionTarget>)]) -> Vec<u32> {
    /// The commands a line plays before its first draw, every option of it followed.
    fn commands<'a>(step: &'a LineStep, out: &mut Vec<&'a Command>) {
        match step {
            LineStep::Command { command, next, .. } => {
                out.push(command);
                commands(next, out);
            }
            LineStep::Choice { next, .. } => commands(next, out),
            LineStep::Options { options, .. } => {
                for option in options {
                    commands(&option.line, out);
                }
            }
            LineStep::Chance { .. } | LineStep::End { .. } => {}
        }
    }
    let all: Vec<Vec<&Command>> = lines
        .iter()
        .map(|(_, _, line, _)| {
            let mut out = Vec::new();
            commands(line, &mut out);
            out
        })
        .collect();
    lines
        .iter()
        .enumerate()
        .map(|(i, (_, _, line, _))| {
            let shared = |command: &Command| {
                all.iter()
                    .enumerate()
                    .any(|(j, others)| j != i && others.contains(&command))
            };
            let mut count = 0;
            let mut step = line;
            loop {
                step = match step {
                    LineStep::Command { command, .. } if shared(command) => break,
                    LineStep::Command { next, .. } | LineStep::Choice { next, .. } => next,
                    _ => break,
                };
                count += 1;
            }
            count
        })
        .collect()
}

pub(super) fn chain(steps: Vec<Played>, end: LineStep) -> LineStep {
    steps.into_iter().rev().fold(end, |next, (step, nodes)| {
        let odds = next.odds();
        match step {
            Step::Command(command) => LineStep::Command {
                odds,
                command,
                nodes,
                next: Box::new(next),
            },
            Step::Choice(picks) => LineStep::Choice {
                odds,
                picks,
                nodes,
                next: Box::new(next),
            },
        }
    })
}

/// Whether the script's effect is a plain draw (the player draws n, nothing else) and a line
/// rule classifies it (rule 5).
pub(super) fn plain_draw(script: &Script) -> bool {
    let plain = !script.steps.is_empty()
        && script.steps.iter().all(|e| {
            matches!(
                e,
                Effect::Draw {
                    each_player: false,
                    ..
                }
            )
        });
    plain && all_classified(script)
}

/// Whether the script draws for its player (a draw of its own, not each player's) and a line
/// rule classifies every effect of it (rule 5's drawing Abilities, owner 2026-12-09): what else
/// it does (Run Away Draw shuffling its Pokémon into the deck) runs in the engine, and the line
/// goes on from the state it leaves.
pub(super) fn draws_for_player(script: &Script) -> bool {
    draws_own(script) && all_classified(script)
}

/// Whether one of the script's steps draws for its player (not each player's draw).
fn draws_own(script: &Script) -> bool {
    script
        .steps
        .iter()
        .any(|e| e.walk().any(|f| f.draws && !f.touches_opponents_hand))
}

/// Whether a line rule classifies every effect of the script. A card with an effect no rule
/// classifies is never played (`docs/solver.md`, "Outs", Not considered).
fn all_classified(script: &Script) -> bool {
    script.costs.iter().chain(&script.steps).all(classified)
}

fn classified(effect: &Effect) -> bool {
    effect.walk().all(|f| f.classified)
}

/// The prints of the player's decklist with a copy in the hand or the deck whose card file
/// has an effect no line rule classifies (a Trainer's or an Ability's), in the decklist's
/// order.
fn not_considered(cards: &crate::card_data::Cards, s: &Session, player: crate::game::Player) -> Vec<Print> {
    let state = s.state();
    let me = &state.players[player as usize];
    let Some(list) = s.record().start.players[player as usize].deck.contents.as_ref() else {
        return Vec::new();
    };
    let in_deck = |print: &str| {
        me.deck
            .contents
            .iter()
            .flatten()
            .any(|(p, n)| p == print && *n > 0)
    };
    let in_hand = |print: &str| me.hand.iter().any(|&id| state.print_of(id) == Some(print));
    list.iter()
        .map(|(print, _)| print)
        .filter(|print| in_hand(print) || in_deck(print))
        .filter(|print| {
            let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
                return false;
            };
            let scripts: Vec<&Script> = match &def.effect {
                CardEffect::Item(script) | CardEffect::Supporter(script) => vec![script],
                CardEffect::Pokemon(pokemon) => pokemon.ability.iter().map(|a| &a.script).collect(),
                CardEffect::Energy(e) => e.on_attach.iter().map(|t| &t.script).collect(),
                CardEffect::Tool | CardEffect::Stadium => Vec::new(),
            };
            scripts.iter().any(|script| !all_classified(script))
        })
        .cloned()
        .collect()
}
