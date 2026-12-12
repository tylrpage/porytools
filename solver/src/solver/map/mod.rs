//! The map of ways (M6c, ADR 0010; `docs/solver.md`, "The map of ways"), built beside the
//! solver the site runs, which it doesn't change. Step 1 so far: the goal "X is Active" this
//! turn, with cards searched for, taken back from the discard pile or drawn, answered with its
//! odds (a chance step valued over the outcomes the map tells apart, `chance.rs`) and its
//! line.
//!
//! - The catalogue (`catalogue.rs`): what each effect of the decklist needs and moves, read by
//!   DSL word, with the retreat entered as an effect of the same shape.
//! - The map (`graph.rs`): a node per piece and per way, the lookup from each card and
//!   Ability, and each way alive, unmet or dead, worked out from the position.
//! - The lines (`lines.rs`): each way's needs made, then its play proposed to the engine,
//!   which decides; the line with the best odds that makes the goal is kept. The answer is a
//!   range (ADR 0011): chance steps' groups valued in the ranking's order, the floor counting
//!   those not valued for nothing, the ceiling for the most they could give.
//! - The dump (`dump`): the map and every line tried, as text, for debugging.

mod catalogue;
mod chance;
mod graph;
mod lines;

use std::fmt::Write;
use std::time::{Duration, Instant};

use crate::card_data::Cards;
use crate::engine::Session;
use crate::game::{Player, Print};

use super::facts::Spot;
use super::{Goal, Horizon, Opened, Place, Question, SolveError, open};
use catalogue::{Action, Source};
use graph::{Group, Map, Piece, Status};
pub use lines::{LeftOut, MapPlay, Stop};
use lines::{Lines, Range};

/// The map's answer to a question: a range (ADR 0011).
#[derive(Clone, Debug, PartialEq)]
pub struct MapAnswer {
    /// 0 to 1: the best odds over what was explored, each group not valued counting for
    /// nothing; the kept line's odds. Never above the truth.
    pub floor: f64,
    /// 0 to 1: the same with each group not valued counting for the most it could give.
    /// Equal to the floor when everything that could move the answer was valued.
    pub ceiling: f64,
    /// Why it stopped: everything valued, the width, or the position budget.
    pub stop: Stop,
    /// The groups not valued that could still move the answer, by the line they are on.
    pub left_out: Vec<LeftOut>,
    /// The positions made (each play proposed, each group valued).
    pub positions: u64,
    /// The goal holds at the node: no play.
    pub already_true: bool,
    /// The line kept (the best floor, then the fewest plays to its likeliest end), to its
    /// likeliest end where the goal holds (a chance step's outcome among its moves).
    pub line: Vec<MapPlay>,
    /// For a 0% because a piece has no way left, that piece, named ("Riolu in the Active
    /// Spot").
    pub no_way: Option<String>,
    /// The map and every line tried, as text.
    pub dump: String,
}

/// The width the range stops at by default: 1 percentage point (ADR 0011, a number to tune).
pub const WIDTH: f64 = 0.01;

/// When the range stops narrowing: narrower than `width`, or past `max_positions` positions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub width: f64,
    pub max_positions: u64,
}

impl Limits {
    /// Every group that could move the answer valued: the floor and the ceiling meet.
    pub const TO_THE_END: Limits = Limits {
        width: 0.0,
        max_positions: u64::MAX,
    };
}

/// The map's answer to the question (`Question`: a record, a node, a goal and the settings, as
/// the site's solver takes), run to the end. So far the goal "X is Active" this turn; any
/// other is `NotAnsweredYet`. The thinning level doesn't change the map (ADR 0010, "A setting
/// filters plays"); no play it filters is proposed yet.
pub fn map_answer(q: &Question) -> Result<MapAnswer, SolveError> {
    map_answer_with(q, Limits::TO_THE_END)
}

/// As `map_answer`, stopping at `limits`' width or position budget.
pub fn map_answer_with(q: &Question, limits: Limits) -> Result<MapAnswer, SolveError> {
    answer(q, limits, None, &mut MapCost::default())
}

/// What one answer cost: the map's size, the time to build it apart from the time to value
/// the lines, and whether the build hit its cap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MapCost {
    pub pieces: usize,
    pub ways: usize,
    pub build: Duration,
    pub valuing: Duration,
    /// The build passed its cap and stopped: the answer is `TooBig`, with the pieces and ways
    /// grown by then.
    pub build_capped: bool,
}

/// As `map_answer_with`, timed: the build stops past `build_cap` (the answer is then `TooBig`
/// with `build_capped` set); `limits` stop the valuing only.
pub fn map_answer_timed(
    q: &Question,
    limits: Limits,
    build_cap: Duration,
) -> (Result<MapAnswer, SolveError>, MapCost) {
    let mut cost = MapCost::default();
    let answer = answer(q, limits, Some(build_cap), &mut cost);
    (answer, cost)
}

fn answer(
    q: &Question,
    limits: Limits,
    build_cap: Option<Duration>,
    cost: &mut MapCost,
) -> Result<MapAnswer, SolveError> {
    let Goal::InPlay {
        cards: group,
        at_least: 1,
        place: Place::Active,
    } = q.goal
    else {
        return Err(SolveError::NotAnsweredYet);
    };
    if q.horizon != Horizon::ThisTurn {
        return Err(SolveError::NotAnsweredYet);
    }
    let goal = Piece::Pokemon {
        cards: Group::of(group),
        at: graph::At::Active,
    };
    let (search, s) = match open(
        q.cards,
        q.record,
        q.node,
        q.goal,
        q.horizon,
        q.going,
        q.speed_ups,
        u64::MAX,
    )? {
        Opened::AlreadyTrue => {
            return Ok(MapAnswer {
                floor: 1.0,
                ceiling: 1.0,
                stop: Stop::Explored,
                left_out: Vec::new(),
                positions: 0,
                already_true: true,
                line: Vec::new(),
                no_way: None,
                dump: format!("GOAL  {}: holds at the node, no play\n", goal.describe(q.cards)),
            });
        }
        Opened::Search(search, s) => (search, s),
    };
    let player = s.state().turn_player().ok_or(SolveError::NotATurn)?;
    // Timed only when asked: `Instant` isn't there in the browser.
    let started = build_cap.map(|cap| (Instant::now(), cap));
    let map = match Map::build_by(
        q.cards,
        &decklist(&s, player),
        goal,
        started.map(|(at, cap)| at + cap),
    ) {
        Ok(map) => map,
        Err((pieces, ways)) => {
            *cost = MapCost {
                pieces,
                ways,
                build: started.map_or(Duration::ZERO, |(at, _)| at.elapsed()),
                valuing: Duration::ZERO,
                build_capped: true,
            };
            return Err(SolveError::TooBig);
        }
    };
    cost.pieces = map.pieces.len();
    cost.ways = map.ways.len();
    let valuing = started.map(|(at, _)| {
        let now = Instant::now();
        cost.build = now - at;
        now
    });
    let ceiling = |at: &Session| search.ceiling(at).unwrap_or(1.0);
    let mut lines = Lines::new(&map, player, &ceiling);
    let range = lines.range(&s, limits.width, limits.max_positions);
    if let Some(at) = valuing {
        cost.valuing = at.elapsed();
    }
    let tried = std::mem::take(&mut lines.tried);
    let positions = lines.positions.get();
    let no_way = (range.floor == 0.0 && !map.has_way(map.root, &s, player, &mut Vec::new()))
        .then(|| map.pieces[map.root].describe(q.cards));
    let dump = dump(&map, &s, player, &tried, &range, no_way.as_deref());
    Ok(MapAnswer {
        floor: range.floor,
        ceiling: range.ceiling,
        stop: range.stop,
        left_out: range.left_out,
        positions,
        already_true: false,
        line: range.line,
        no_way,
        dump,
    })
}

/// The player's decklist, each print once: the record's when it holds it, else the prints of
/// the player's cards it has seen.
fn decklist(s: &Session, player: Player) -> Vec<Print> {
    let mut prints: Vec<Print> = Vec::new();
    let mut add = |p: &str| {
        if !prints.iter().any(|q| q == p) {
            prints.push(p.to_string());
        }
    };
    if let Some(list) = &s.record().start.players[player as usize].deck.contents {
        for (print, _) in list {
            add(print);
        }
    }
    let state = s.state();
    let me = &state.players[player as usize];
    let in_play = me
        .active
        .iter()
        .chain(&me.bench)
        .flat_map(|pk| pk.stack.iter().chain(&pk.attached));
    // The Stadium in play, either player's: the player may use it.
    for &id in me
        .hand
        .iter()
        .chain(&me.discard)
        .chain(in_play)
        .chain(&state.stadium)
    {
        if let Some(print) = state.print_of(id) {
            add(print);
        }
    }
    prints
}

impl Map {
    /// A way's name: its source, and the mode for a card with modes ("Kieran, mode 1").
    pub(crate) fn way_name(&self, way: usize, cards: &Cards) -> String {
        let entry = &self.catalogue.entries[self.ways[way].entry];
        let name = |print: &str| {
            cards
                .of_print(print)
                .map_or(print.to_string(), |c| c.name.clone())
        };
        let mut out = match &entry.source {
            Source::Action(Action::Retreat) => "retreat".to_string(),
            Source::Action(Action::Attach) => "attach an Energy".to_string(),
            Source::Action(Action::Bench) => "bench".to_string(),
            Source::Action(Action::Evolve) => "evolve".to_string(),
            Source::Action(Action::Tool) => "attach a Tool".to_string(),
            Source::Action(Action::Stadium) => "play a Stadium".to_string(),
            Source::Trainer(p) | Source::AttachTrigger(p) => name(p),
            Source::Stadium(p) => format!("use {}", name(p)),
            Source::Ability { print, .. } => {
                let card = cards.of_print(print);
                let ability = card.and_then(|c| c.abilities.first()).map(|a| a.name.clone());
                format!(
                    "{}'s {}",
                    name(print),
                    ability.unwrap_or_else(|| "Ability".into())
                )
            }
        };
        for m in &entry.modes {
            write!(out, ", mode {}", m + 1).unwrap();
        }
        out
    }
}

/// A chance as a percentage: whole at 0 and 100, else to 2 decimals.
fn percent(p: f64) -> String {
    if p <= 0.0 || p >= 1.0 {
        format!("{:.0}%", p * 100.0)
    } else {
        format!("{:.2}%", p * 100.0)
    }
}

fn place(spot: Spot) -> &'static str {
    match spot {
        Spot::Hand => "hand",
        Spot::Discard => "discard pile",
        Spot::Deck => "deck",
        Spot::Active => "Active Spot",
        Spot::Bench => "Bench",
        Spot::OnActive => "attached to the Active",
        Spot::OnBench => "attached to a Benched Pokémon",
        Spot::Stadium => "Stadium in play",
    }
}

/// The text dump: the pieces (holds or not), the ways (what each needs and moves, alive,
/// unmet or dead), the lookup, every line tried and the answer.
fn dump(
    map: &Map,
    s: &Session,
    player: Player,
    tried: &[lines::Tried],
    range: &Range,
    no_way: Option<&str>,
) -> String {
    let cards = s.card_data();
    let mut out = String::new();
    let w = &mut out;
    writeln!(w, "GOAL  p{}  {}", map.root, map.pieces[map.root].describe(cards)).unwrap();
    writeln!(w, "PIECES").unwrap();
    for (i, piece) in map.pieces.iter().enumerate() {
        let holds = if piece.holds(s, player) {
            "holds"
        } else if map.has_way(i, s, player, &mut Vec::new()) {
            "doesn't hold, has a way"
        } else if piece.never_again_this_turn() {
            "doesn't hold, never again this turn"
        } else {
            "doesn't hold, no way"
        };
        writeln!(w, "  p{i}  {}: {holds}", piece.describe(cards)).unwrap();
    }
    writeln!(w, "WAYS").unwrap();
    for (i, way) in map.ways.iter().enumerate() {
        let entry = &map.catalogue.entries[way.entry];
        let needs: Vec<String> = way.needs.iter().map(|n| format!("p{n}")).collect();
        let moves: Vec<String> = entry
            .moves
            .iter()
            .map(|m| {
                let what = if m.cards.is_any() {
                    String::new()
                } else {
                    format!("passing {} ", graph::filter_text(&m.cards))
                };
                let onto = if m.onto { " onto what it evolves from" } else { "" };
                format!("{what}{} → {}{onto}", place(m.from), place(m.to))
            })
            .collect();
        let status = match map.status(i, s, player) {
            Status::Alive => "alive".to_string(),
            Status::Unmet => "unmet".to_string(),
            Status::Dead {
                piece,
                for_the_turn: true,
            } => format!("dead for the turn (p{piece})"),
            Status::Dead { piece, .. } => format!("dead (p{piece} has no way)"),
            Status::NoNearer => format!(
                "dead (on a copy with the card put into play, p{} is no nearer)",
                way.serves
            ),
        };
        writeln!(
            w,
            "  w{i}  {}{} → p{} [puts a card {}]  needs {}  moves {}: {status}",
            map.way_name(i, cards),
            if way.drawn { " (a draw)" } else { "" },
            way.serves,
            match way.to {
                Spot::Hand => "into the hand",
                Spot::Discard => "into the discard pile",
                Spot::Deck => "into the deck",
                Spot::Active => "into the Active Spot",
                Spot::Bench => "onto the Bench",
                Spot::OnActive => "onto the Active",
                Spot::OnBench => "onto a Benched Pokémon",
                Spot::Stadium => "into play as the Stadium",
            },
            needs.join(", "),
            moves.join("; "),
        )
        .unwrap();
    }
    writeln!(w, "LOOKUP").unwrap();
    for (print, looked) in &map.lookup {
        if looked.meets.is_empty() && looked.is.is_empty() {
            continue;
        }
        let name = cards.of_print(print).map_or(print.clone(), |c| c.name.clone());
        let meets: Vec<String> = looked.meets.iter().map(|p| format!("p{p}")).collect();
        let is: Vec<String> = looked.is.iter().map(|x| format!("w{x}")).collect();
        writeln!(
            w,
            "  {name} ({print}): meets [{}], is [{}]",
            meets.join(", "),
            is.join(", ")
        )
        .unwrap();
    }
    writeln!(w, "LINES").unwrap();
    for t in tried {
        let plays: Vec<&str> = t.plays.iter().map(|p| p.way.as_str()).collect();
        let end = match &t.end {
            lines::End::Makes => "makes it".to_string(),
            lines::End::Short => "short, its piece's other ways follow".to_string(),
            lines::End::Chance(n) => {
                format!("past a chance step, the map read again at each of its {n} groups")
            }
            lines::End::Dropped(why) => format!("dropped: {why}"),
        };
        let plays = if plays.is_empty() {
            "no play".to_string()
        } else {
            plays.join(", ")
        };
        match t.way {
            Some(way) => writeln!(w, "  by w{way}: {plays}: {end}").unwrap(),
            None => writeln!(w, "  by the draw: {plays}: {end}").unwrap(),
        }
    }
    let plays: Vec<&str> = range.line.iter().map(|p| p.way.as_str()).collect();
    if range.ceiling > range.floor {
        write!(
            w,
            "ANSWER  {} to {}",
            percent(range.floor),
            percent(range.ceiling)
        )
        .unwrap();
    } else {
        write!(w, "ANSWER  {}", percent(range.floor)).unwrap();
    }
    if !plays.is_empty() {
        write!(w, ": {}", plays.join(", ")).unwrap();
    }
    if let Some(piece) = no_way {
        write!(w, "; no way to {piece}").unwrap();
    }
    writeln!(w).unwrap();
    match range.stop {
        Stop::Explored => {}
        Stop::Width => writeln!(w, "STOPPED  at the width").unwrap(),
        Stop::Budget => writeln!(w, "STOPPED  at the position budget").unwrap(),
    }
    for l in &range.left_out {
        writeln!(
            w,
            "LEFT OUT  {}: {} groups, chance {}",
            l.line,
            l.groups,
            percent(l.chance)
        )
        .unwrap();
    }
    out
}

/// How many cards the player hasn't seen (their deck as they know it, with their unknown
/// prizes), for the tests' closed forms.
#[cfg(test)]
pub(crate) fn unseen_count(s: &Session, player: Player) -> u32 {
    graph::in_deck(s, player).iter().map(|(_, n)| n).sum()
}
