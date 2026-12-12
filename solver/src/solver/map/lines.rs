//! The lines (ADR 0010, "The engine is asked") and the range (ADR 0011): from the goal piece
//! down its ways, each way's needs made first, then the way's play proposed to the engine,
//! which decides. A refused play drops the line (ADR 0007). A way whose play leaves its piece
//! short (one Energy of a Retreat Cost of two) is followed by the piece's other ways from
//! there, each way once. A way to a piece the engine works out (the Retreat Cost paid) is
//! played with the card and place the engine found bring it nearer on a copy of the position
//! (`Map::nearer`), and dropped when none does.
//!
//! **The answer is a range** (ADR 0011). A chance step on a play (a draw, the first deck
//! search's `Prizes` chance, a coin flip) ends the line's plays: its outcomes are the draw
//! groups (`chance.rs`), and at each the map is read again from the goal, so no play before a
//! chance step depends on its outcome. The answer is a tree: a **read** of the map at a
//! position is the best of its lines (a line that makes the goal with no chance step, worth 1,
//! or a line ending in a chance step, worth its groups' chances times what each is worth); a
//! group is **open** until valued. The **floor** counts each open group for nothing, the
//! **ceiling** for the most it could give (1, and a read never more than the goal's ceiling
//! there, `ceiling.rs`). **One ranking**: the open groups by the chance of reaching them times
//! the gap there (all of it, as nothing is known of an open group), the top one valued next
//! (a read of the map there, which follows every way from that position at once: they share
//! its chance and its gap). A group under a line that can no longer be the best is never
//! valued. It stops when the range is narrower than the width, at the position budget, or
//! with nothing open.

use std::cmp::Ordering;
use std::collections::BinaryHeap;
use std::rc::Rc;

use crate::engine::{Choice, ChoiceKind, Command, Outcome, Pause, Pick, Put, Session};
use crate::game::queries::abilities_used_this_turn;
use crate::game::state::Pokemon;
use crate::game::{Id, Player};
use crate::solver::Move;

use super::catalogue::{Action, Source};
use super::chance;
use super::graph::{At, Map, Piece};
use crate::solver::facts::Spot;

/// How many reads of the map lie above a group at most: each read follows a chance step that
/// spends a card or a limit of the turn, so a real line stays far below it. A group deeper is
/// left open.
const MAX_READS: usize = 64;

/// One play of a line: what it is, and the commands and answers that play it.
#[derive(Clone, Debug, PartialEq)]
pub struct MapPlay {
    /// The way played, for the dump and the tests ("retreat", "Switch", "Kieran, mode 1").
    pub way: String,
    pub moves: Vec<Move>,
}

/// A line the search tried: its plays, and how it ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tried {
    /// The way the line ends with (`None`: the draw for the turn).
    pub(crate) way: Option<usize>,
    pub(crate) plays: Vec<MapPlay>,
    pub(crate) end: End,
}

/// How a line tried ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum End {
    /// The piece it serves holds after it.
    Makes,
    /// Played, the piece still short: the piece's other ways follow.
    Short,
    /// A chance step was on it, with this many draw groups: at each the map is read again
    /// from the goal, in the ranking's order.
    Chance(usize),
    /// Why the line was dropped.
    Dropped(String),
}

/// A point of a line with no chance step before it: the session there and the plays to it.
#[derive(Clone)]
pub(crate) struct Branch<'c> {
    pub(crate) s: Session<'c>,
    pub(crate) plays: Vec<MapPlay>,
}

/// A line ending in a chance step: its node in the tree (its groups) and the plays before the
/// chanced play.
struct Alt {
    node: usize,
    plays: Vec<MapPlay>,
}

/// What `make` finds for a piece: the line that makes it with no chance step (the fewest
/// plays), to go on from; and every line that ends in a chance step on the way, each an
/// option of its own (its groups' worth is read from the goal).
#[derive(Default)]
struct Made<'c> {
    det: Option<Branch<'c>>,
    alts: Vec<Alt>,
}

impl<'c> Made<'c> {
    /// Keeps `b` as the line to go on from when it has fewer plays (the first on a tie).
    fn offer(&mut self, b: Branch<'c>) {
        if self.det.as_ref().is_none_or(|d| b.plays.len() < d.plays.len()) {
            self.det = Some(b);
        }
    }
}

/// A play proposed and driven: at the player's next command, or at a chance step.
enum Driven<'c> {
    Commands(Box<Session<'c>>, MapPlay),
    Chance(Step<'c>),
}

/// A chance step on a play: the session paused at it, its groups, and how the play goes on.
struct Step<'c> {
    at: Rc<Session<'c>>,
    outcomes: Vec<(Outcome, f64)>,
    /// The way being played (`None`: the draw for the turn).
    way: Option<usize>,
    mode: usize,
    target: Option<Id>,
    play: MapPlay,
}

/// A group not valued yet: its outcome and how the play goes on from it.
struct Open<'c> {
    at: Rc<Session<'c>>,
    outcome: Outcome,
    way: Option<usize>,
    mode: usize,
    target: Option<Id>,
    play: MapPlay,
}

enum Kind<'c> {
    /// The goal holds: worth 1.
    Holds,
    /// A group not valued yet.
    Open(Box<Open<'c>>),
    /// The chance-weighted sum of its children (a chance step's groups, a group valued).
    Sum(Vec<usize>),
    /// The best of its children: a read of the map, each child a line.
    Best(Vec<usize>),
}

/// A node of the answer's tree, with its floor and ceiling.
struct Node<'c> {
    parent: Option<usize>,
    /// Its chance under a `Sum` parent (1 under `Best`).
    weight: f64,
    /// The chance of reaching it from the start.
    reach: f64,
    /// The most it can be worth.
    cap: f64,
    lo: f64,
    hi: f64,
    /// The plays from the parent's position to this node's.
    plays: Vec<MapPlay>,
    /// How many reads of the map lie above it.
    depth: usize,
    kind: Kind<'c>,
}

/// Why the range stopped narrowing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// Every group that could move the answer was valued: the floor and the ceiling meet.
    Explored,
    /// The range is narrower than the width asked.
    Width,
    /// The position budget is spent.
    Budget,
}

/// Groups left out of the answer, by the line they are on.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOut {
    /// The plays to the chance step, by name ("Gwynn"; "Switch, Draw 4 Supporter").
    pub line: String,
    /// How many of its groups weren't valued.
    pub groups: usize,
    /// The chance of reaching them, summed.
    pub chance: f64,
}

/// An open group's place in the ranking: the chance of reaching it times its gap, then the
/// first made.
#[derive(PartialEq)]
struct Ranked(f64, usize);

impl Eq for Ranked {}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(other.1.cmp(&self.1))
    }
}

/// An end where the goal holds: its chance and the plays to it.
type Reached = (f64, Vec<MapPlay>);

/// The answer's range when the search stopped.
pub(crate) struct Range {
    pub(crate) floor: f64,
    pub(crate) ceiling: f64,
    pub(crate) stop: Stop,
    /// The line kept, to its likeliest end where the goal holds.
    pub(crate) line: Vec<MapPlay>,
    pub(crate) left_out: Vec<LeftOut>,
}

pub(crate) struct Lines<'m, 'c> {
    pub(crate) map: &'m Map,
    pub(crate) player: Player,
    /// Every line tried, in the order tried, for the dump.
    pub(crate) tried: Vec<Tried>,
    /// Positions made so far (each play proposed, each group valued).
    pub(crate) positions: std::cell::Cell<u64>,
    /// The goal's ceiling at a position (`ceiling.rs`).
    pub(crate) ceiling: &'m dyn Fn(&Session<'c>) -> f64,
    nodes: Vec<Node<'c>>,
    ranking: BinaryHeap<Ranked>,
}

impl<'m, 'c> Lines<'m, 'c> {
    pub(crate) fn new(map: &'m Map, player: Player, ceiling: &'m dyn Fn(&Session<'c>) -> f64) -> Self {
        Lines {
            map,
            player,
            tried: Vec::new(),
            positions: std::cell::Cell::new(0),
            ceiling,
            nodes: Vec::new(),
            ranking: BinaryHeap::new(),
        }
    }

    fn count(&self, n: usize) {
        self.positions.set(self.positions.get().saturating_add(n as u64));
    }

    /// The range from `s`: the map read there, then the open groups valued in the ranking's
    /// order until the range is narrower than `width`, the positions pass `max_positions`, or
    /// nothing that could move the answer is left open.
    pub(crate) fn range(&mut self, s: &Session<'c>, width: f64, max_positions: u64) -> Range {
        let root = self.read(s);
        self.settle(0, None);
        let stop = loop {
            let r = &self.nodes[root];
            if r.hi <= r.lo {
                break Stop::Explored;
            }
            if r.hi - r.lo < width {
                break Stop::Width;
            }
            if self.positions.get() >= max_positions {
                break Stop::Budget;
            }
            let Some(next) = self.next_open() else {
                break Stop::Explored;
            };
            self.value_group(next);
        };
        let (floor, ceiling) = self.exact(root);
        let line = {
            let ends = self.ends(root);
            let mut best: Option<&(f64, Vec<MapPlay>)> = None;
            for e in &ends {
                if best.is_none_or(|b| e.0 > b.0 + 1e-12) {
                    best = Some(e);
                }
            }
            best.map(|b| b.1.clone()).unwrap_or_default()
        };
        Range {
            floor,
            ceiling,
            stop,
            line,
            left_out: if stop == Stop::Explored {
                Vec::new()
            } else {
                self.left_out()
            },
        }
    }

    fn add(&mut self, plays: Vec<MapPlay>, weight: f64, kind: Kind<'c>) -> usize {
        self.nodes.push(Node {
            parent: None,
            weight,
            reach: 0.0,
            cap: 1.0,
            lo: 0.0,
            hi: 1.0,
            plays,
            depth: 0,
            kind,
        });
        self.nodes.len() - 1
    }

    /// A node over `children`, each made its child.
    fn over(&mut self, kind: Kind<'c>, cap: f64) -> usize {
        let n = self.add(Vec::new(), 1.0, kind);
        self.nodes[n].cap = cap;
        let children = match &self.nodes[n].kind {
            Kind::Sum(c) | Kind::Best(c) => c.clone(),
            _ => Vec::new(),
        };
        for c in children {
            self.nodes[c].parent = Some(n);
        }
        n
    }

    /// The groups of a chance step, each open, under one `Sum`.
    fn chance_node(&mut self, step: Step<'c>) -> usize {
        let mut children = Vec::new();
        for (outcome, p) in step.outcomes {
            let open = Open {
                at: Rc::clone(&step.at),
                outcome,
                way: step.way,
                mode: step.mode,
                target: step.target,
                play: step.play.clone(),
            };
            children.push(self.add(Vec::new(), p, Kind::Open(Box::new(open))));
        }
        self.over(Kind::Sum(children), 1.0)
    }

    /// Reads the map at `s` from the goal: a `Best` of its lines (made now, their chance steps'
    /// groups open), or at a chance step of the player's own (the draw for the turn when the
    /// analysis starts before it), a `Sum` of its groups.
    fn read(&mut self, s: &Session<'c>) -> usize {
        if let Pause::Chance(chance) = s.pause().clone() {
            let outcomes = chance::outcomes(self.map, s, &chance, self.player).unwrap_or_default();
            return self.chance_node(Step {
                at: Rc::new(s.clone()),
                outcomes,
                way: None,
                mode: 0,
                target: None,
                play: MapPlay {
                    way: "the draw".into(),
                    moves: Vec::new(),
                },
            });
        }
        let made = self.make(self.map.root, s, &mut Vec::new());
        let mut children = Vec::new();
        if let Some(end) = made.det {
            children.push(self.add(end.plays, 1.0, Kind::Holds));
        }
        // The same chance step reached through several pieces is one line: kept once.
        // Compared by their moves: two ways may name one play ("attach an Energy" of Enriching
        // Energy and its attach trigger).
        let mut seen: Vec<Vec<Vec<Move>>> = Vec::new();
        for alt in made.alts {
            let step = match &self.nodes[alt.node].kind {
                Kind::Sum(c) => c.first().and_then(|&c| match &self.nodes[c].kind {
                    Kind::Open(open) => Some(open.play.moves.clone()),
                    _ => None,
                }),
                _ => None,
            };
            let mut key: Vec<Vec<Move>> = alt.plays.iter().map(|p| p.moves.clone()).collect();
            key.extend(step);
            if seen.contains(&key) {
                // Never valued: its groups leave the tree.
                if let Kind::Sum(c) = std::mem::replace(&mut self.nodes[alt.node].kind, Kind::Sum(Vec::new()))
                {
                    for c in c {
                        self.nodes[c].kind = Kind::Sum(Vec::new());
                    }
                }
                continue;
            }
            self.nodes[alt.node].plays = alt.plays;
            seen.push(key);
            children.push(alt.node);
        }
        let cap = if children.is_empty() {
            0.0
        } else {
            (self.ceiling)(s)
        };
        self.over(Kind::Best(children), cap)
    }

    /// Works out the floor and ceiling of the nodes made from index `from` on (children before
    /// parents), their reach and depth from their parents, puts their open groups in the
    /// ranking, then carries the change up from `changed` (an older node whose children they
    /// are).
    fn settle(&mut self, from: usize, changed: Option<usize>) {
        for n in from..self.nodes.len() {
            let (lo, hi) = self.worth(n);
            self.nodes[n].lo = lo;
            self.nodes[n].hi = hi;
        }
        for n in (from..self.nodes.len()).rev() {
            let Some(p) = self.nodes[n].parent else {
                self.nodes[n].reach = 1.0;
                continue;
            };
            let (reach, depth) = (self.nodes[p].reach, self.nodes[p].depth);
            let under_sum = matches!(self.nodes[p].kind, Kind::Sum(_));
            let read = matches!(self.nodes[n].kind, Kind::Best(_));
            let node = &mut self.nodes[n];
            node.reach = if under_sum { reach * node.weight } else { reach };
            node.depth = depth + usize::from(read);
        }
        for n in from..self.nodes.len() {
            let node = &self.nodes[n];
            if matches!(node.kind, Kind::Open(_)) && node.depth < MAX_READS {
                self.ranking.push(Ranked(node.reach * (node.hi - node.lo), n));
            }
        }
        let mut at = changed;
        while let Some(n) = at {
            let (lo, hi) = self.worth(n);
            let node = &mut self.nodes[n];
            if lo == node.lo && hi == node.hi {
                break;
            }
            node.lo = lo;
            node.hi = hi;
            at = node.parent;
        }
    }

    /// A node's floor and ceiling from its children's.
    fn worth(&self, n: usize) -> (f64, f64) {
        let node = &self.nodes[n];
        let (lo, hi) = match &node.kind {
            Kind::Holds => (1.0, 1.0),
            Kind::Open(_) => (0.0, 1.0),
            Kind::Sum(c) => c.iter().fold((0.0, 0.0), |(lo, hi), &c| {
                let c = &self.nodes[c];
                (lo + c.weight * c.lo, hi + c.weight * c.hi)
            }),
            Kind::Best(c) => c.iter().fold((0.0, 0.0), |(lo, hi), &c| {
                let c = &self.nodes[c];
                (f64::max(lo, c.lo), f64::max(hi, c.hi))
            }),
        };
        (lo, hi.min(node.cap).max(lo))
    }

    /// The floor and ceiling of `n` worked out again from its leaves, in order, so the answer
    /// doesn't carry the rounding of the updates.
    fn exact(&self, n: usize) -> (f64, f64) {
        let node = &self.nodes[n];
        let (lo, hi) = match &node.kind {
            Kind::Holds => (1.0, 1.0),
            Kind::Open(_) => (0.0, 1.0),
            Kind::Sum(c) => c.iter().fold((0.0, 0.0), |(lo, hi), &c| {
                let (l, h) = self.exact(c);
                let w = self.nodes[c].weight;
                (lo + w * l, hi + w * h)
            }),
            Kind::Best(c) => c.iter().fold((0.0, 0.0), |(lo, hi), &c| {
                let (l, h) = self.exact(c);
                (f64::max(lo, l), f64::max(hi, h))
            }),
        };
        (lo, hi.min(node.cap).max(lo))
    }

    /// Whether valuing open group `n` could still move the answer: not when a line above it
    /// can't be worth more than the best line of its read already is.
    fn matters(&self, n: usize) -> bool {
        let mut at = n;
        while let Some(p) = self.nodes[at].parent {
            if matches!(self.nodes[p].kind, Kind::Best(_)) && self.nodes[at].hi <= self.nodes[p].lo + 1e-15 {
                return false;
            }
            at = p;
        }
        true
    }

    /// The top of the ranking that could still move the answer.
    fn next_open(&mut self) -> Option<usize> {
        while let Some(Ranked(_, n)) = self.ranking.pop() {
            if matches!(self.nodes[n].kind, Kind::Open(_)) && self.matters(n) {
                return Some(n);
            }
        }
        None
    }

    /// Values open group `n`: its outcome called, the rest of the play driven, and the map read
    /// again from the goal where the player's next command is (a further chance step on the
    /// play is a `Sum` of open groups).
    fn value_group(&mut self, n: usize) {
        let Kind::Open(open) = std::mem::replace(&mut self.nodes[n].kind, Kind::Sum(Vec::new())) else {
            return;
        };
        let Open {
            at,
            outcome,
            way,
            mode,
            target,
            mut play,
        } = *open;
        self.count(1);
        let from = self.nodes.len();
        let mut s = (*at).clone();
        let children = match s.call(outcome.clone()) {
            Err(reason) => {
                self.tried.push(Tried {
                    way,
                    plays: vec![play],
                    end: End::Dropped(format!("outcome refused: {reason:?}")),
                });
                Vec::new()
            }
            Ok(()) => {
                play.moves.push(Move::Chance { outcome });
                let driven = match way {
                    Some(way) => self.drive(way, s, play, mode, target),
                    None => Ok(Driven::Commands(Box::new(s), play)),
                };
                match driven {
                    Ok(Driven::Commands(at, play)) => {
                        let r = self.read(&at);
                        self.nodes[r].plays = vec![play];
                        vec![r]
                    }
                    Ok(Driven::Chance(step)) => {
                        let sum = self.chance_node(step);
                        let Kind::Sum(c) =
                            std::mem::replace(&mut self.nodes[sum].kind, Kind::Sum(Vec::new()))
                        else {
                            unreachable!()
                        };
                        c
                    }
                    Err((play, why)) => {
                        self.tried.push(Tried {
                            way,
                            plays: play.into_iter().collect(),
                            end: End::Dropped(why),
                        });
                        Vec::new()
                    }
                }
            }
        };
        for &c in &children {
            self.nodes[c].parent = Some(n);
        }
        self.nodes[n].kind = Kind::Sum(children);
        self.settle(from, Some(n));
    }

    /// The ends of `n` where the goal holds, each with its chance and the plays to it: at a
    /// read, those of its best line (the highest floor, then the fewest plays to its likeliest
    /// end, then the first).
    fn ends(&self, n: usize) -> Vec<(f64, Vec<MapPlay>)> {
        let under = |c: usize, ends: Vec<(f64, Vec<MapPlay>)>, w: f64| {
            ends.into_iter()
                .map(|(p, plays)| {
                    let mut all = self.nodes[c].plays.clone();
                    all.extend(plays);
                    (w * p, all)
                })
                .collect::<Vec<_>>()
        };
        match &self.nodes[n].kind {
            Kind::Holds => vec![(1.0, Vec::new())],
            Kind::Open(_) => Vec::new(),
            Kind::Sum(c) => c
                .iter()
                .flat_map(|&c| under(c, self.ends(c), self.nodes[c].weight))
                .collect(),
            Kind::Best(c) => {
                let mut best: Option<(f64, Vec<Reached>)> = None;
                for &c in c {
                    let ends = under(c, self.ends(c), 1.0);
                    let lo = self.nodes[c].lo;
                    let plays = |ends: &[(f64, Vec<MapPlay>)]| {
                        let mut top: Option<&(f64, Vec<MapPlay>)> = None;
                        for e in ends {
                            if top.is_none_or(|t| e.0 > t.0 + 1e-12) {
                                top = Some(e);
                            }
                        }
                        top.map_or(usize::MAX, |t| t.1.len())
                    };
                    let better = match &best {
                        None => !ends.is_empty(),
                        Some((b, be)) => {
                            lo > b + 1e-12 || (lo > b - 1e-12 && !ends.is_empty() && plays(&ends) < plays(be))
                        }
                    };
                    if better {
                        best = Some((lo, ends));
                    }
                }
                best.map(|(_, e)| e).unwrap_or_default()
            }
        }
    }

    /// The open groups that could still move the answer, by the line they are on, the likeliest
    /// first.
    fn left_out(&self) -> Vec<LeftOut> {
        let mut out: Vec<LeftOut> = Vec::new();
        for (n, node) in self.nodes.iter().enumerate() {
            let Kind::Open(open) = &node.kind else {
                continue;
            };
            if !self.matters(n) {
                continue;
            }
            let mut names = vec![open.play.way.clone()];
            let mut at = n;
            loop {
                for p in self.nodes[at].plays.iter().rev() {
                    names.push(p.way.clone());
                }
                match self.nodes[at].parent {
                    Some(p) => at = p,
                    None => break,
                }
            }
            names.reverse();
            let line = names.join(", ");
            match out.iter_mut().find(|l| l.line == line) {
                Some(l) => {
                    l.groups += 1;
                    l.chance += node.reach;
                }
                None => out.push(LeftOut {
                    line,
                    groups: 1,
                    chance: node.reach,
                }),
            }
        }
        out.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        out
    }

    /// What makes `piece` from `s`: the line with no chance step and the fewest plays, and
    /// every line ending in a chance step. A piece that holds is made with no play.
    fn make(&mut self, piece: usize, s: &Session<'c>, above: &mut Vec<usize>) -> Made<'c> {
        let start = Branch {
            s: s.clone(),
            plays: Vec::new(),
        };
        if self.map.pieces[piece].holds(s, self.player) {
            return Made {
                det: Some(start),
                alts: Vec::new(),
            };
        }
        if self.map.above(piece, above) {
            return Made::default();
        }
        above.push(piece);
        let made = self.ways_after(piece, &start, 0, above);
        above.pop();
        made
    }

    /// Each way to `piece` from the `from`th on, played from `start`: where it makes the piece
    /// the line is made; where it leaves it short, the ways after it in the map's order follow
    /// (each set of ways tried once, in that order).
    fn ways_after(
        &mut self,
        piece: usize,
        start: &Branch<'c>,
        from: usize,
        above: &mut Vec<usize>,
    ) -> Made<'c> {
        let mut out = Made::default();
        let ways = self.map.ways_to[piece].clone();
        for (i, &way) in ways.iter().enumerate().skip(from) {
            let (end, alts) = self.through(way, start, above);
            out.alts.extend(alts);
            match end {
                Some((b, true)) => out.offer(b),
                Some((b, false)) => {
                    let more = self.ways_after(piece, &b, i + 1, above);
                    out.alts.extend(more.alts);
                    if let Some(d) = more.det {
                        out.offer(d);
                    }
                }
                None => {}
            }
        }
        out
    }

    /// The way played from `start`, its needs made first (each by its line with no chance
    /// step): the end, with whether the piece it serves holds there; and the lines that end in
    /// a chance step on the way (a need's, or the play's own).
    fn through(
        &mut self,
        way: usize,
        start: &Branch<'c>,
        above: &mut Vec<usize>,
    ) -> (Option<(Branch<'c>, bool)>, Vec<Alt>) {
        let w = &self.map.ways[way];
        let needs = w.needs.clone();
        let serves = w.serves;
        let base = start.plays.len();
        let mut alts = Vec::new();
        let mut b = start.clone();
        for &need in &needs {
            let made = self.make(need, &b.s, above);
            let none = made.alts.is_empty();
            for alt in made.alts {
                let mut plays = b.plays.clone();
                plays.extend(alt.plays);
                alts.push(Alt {
                    node: alt.node,
                    plays,
                });
            }
            match made.det {
                Some(end) => {
                    b.plays.extend(end.plays);
                    b.s = end.s;
                }
                None => {
                    if none {
                        self.tried.push(Tried {
                            way: Some(way),
                            plays: b.plays[base..].to_vec(),
                            end: End::Dropped(format!("no line makes p{need}")),
                        });
                    }
                    return (None, alts);
                }
            }
        }
        let drop = |lines: &mut Self, plays: &[MapPlay], why: String| {
            lines.tried.push(Tried {
                way: Some(way),
                plays: plays[base..].to_vec(),
                end: End::Dropped(why),
            });
        };
        // A later need's line may have undone an earlier one: that end is dropped.
        if let Some(&lost) = needs
            .iter()
            .find(|&&n| !self.map.pieces[n].holds(&b.s, self.player))
        {
            drop(self, &b.plays, format!("p{lost} no longer holds"));
            return (None, alts);
        }
        let chosen = if self.map.pieces[serves].judged_by_engine() {
            match self.map.nearer(way, &b.s, self.player) {
                Some(chosen) => Some(chosen),
                None => {
                    let why = format!("on a copy with the card put into play, p{serves} is no nearer");
                    drop(self, &b.plays, why);
                    return (None, alts);
                }
            }
        } else {
            None
        };
        match self.play(way, chosen, &b.s) {
            Ok(Driven::Commands(at, play)) => {
                let at = *at;
                let mut plays = b.plays.clone();
                plays.push(play);
                let holds = self.map.pieces[serves].holds(&at, self.player);
                self.tried.push(Tried {
                    way: Some(way),
                    plays: plays[base..].to_vec(),
                    end: if holds { End::Makes } else { End::Short },
                });
                (Some((Branch { s: at, plays }, holds)), alts)
            }
            Ok(Driven::Chance(step)) => {
                let mut plays = b.plays[base..].to_vec();
                plays.push(step.play.clone());
                self.tried.push(Tried {
                    way: Some(way),
                    plays,
                    end: End::Chance(step.outcomes.len()),
                });
                let node = self.chance_node(step);
                alts.push(Alt { node, plays: b.plays });
                (None, alts)
            }
            Err((play, why)) => {
                let mut plays = b.plays.clone();
                plays.extend(play);
                drop(self, &plays, why);
                (None, alts)
            }
        }
    }

    /// Proposes the way's play to the engine from `s` and answers its choices (`drive`); with
    /// `chosen` (a way to a piece judged by the engine), the card and the place the engine
    /// found. A refused command drops the line.
    fn play(
        &self,
        way: usize,
        chosen: Option<(Id, Put)>,
        s: &Session<'c>,
    ) -> Result<Driven<'c>, (Option<MapPlay>, String)> {
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let cards = s.card_data();
        let mut label = self.map.way_name(way, cards);
        let piece = |i: Option<usize>| i.map(|i| &self.map.pieces[i]);
        let moved = piece(w.moved);
        let served = &self.map.pieces[w.serves];
        let state = s.state();
        let me = &state.players[self.player as usize];
        let passes = |p: Option<&Piece>, id: Id| {
            p.and_then(Piece::group)
                .is_some_and(|g| state.print_of(id).is_some_and(|print| g.passes(cards, print)))
        };
        let top_passes = |p: Option<&Piece>, pk: &&Pokemon| pk.stack.last().is_some_and(|&id| passes(p, id));
        let in_hand = |p: Option<&Piece>| match chosen {
            Some((card, _)) => Ok(card),
            None => me
                .hand
                .iter()
                .copied()
                .find(|&id| passes(p, id))
                .ok_or_else(|| (None, "no such card in the hand".to_string())),
        };
        let target = match chosen {
            Some((_, Put::Onto(b) | Put::Evolved(b))) => Some(b),
            Some((b, Put::Active)) => Some(b),
            _ => None,
        };
        let refused = |why: String| (None, why);
        let command = match &entry.source {
            Source::Action(Action::Retreat) => {
                // Into the Benched Pokémon the way takes from, or any when it serves another
                // piece (Energy discarded for the cost).
                let to = me
                    .bench
                    .iter()
                    .find(|pk| !matches!(moved, Some(Piece::Pokemon { .. })) || top_passes(moved, pk))
                    .map(|pk| pk.stack[0])
                    .ok_or_else(|| {
                        refused(format!("no Benched Pokémon for p{}", w.moved.unwrap_or(w.serves)))
                    })?;
                Command::Retreat { to }
            }
            Source::Action(Action::Attach) => {
                let card = in_hand(moved)?;
                let onto = match (target, served) {
                    (Some(b), _) => Some(b),
                    (None, Piece::Attached { to: At::Bench, .. }) => me.bench.first().map(|pk| pk.stack[0]),
                    (None, _) => me.active.as_ref().map(|pk| pk.stack[0]),
                }
                .ok_or_else(|| refused("no Pokémon to attach to".into()))?;
                Command::AttachEnergy { card, onto }
            }
            Source::Action(Action::Bench) => Command::PlayBasic {
                card: in_hand(moved)?,
            },
            Source::Action(Action::Evolve) => {
                let card = in_hand(moved)?;
                let onto_piece = piece(w.onto);
                let at = match served {
                    Piece::Pokemon { at: At::Active, .. } => At::Active,
                    _ => At::Bench,
                };
                let onto = target
                    .or_else(|| {
                        me.active
                            .iter()
                            .filter(|_| at == At::Active)
                            .chain(me.bench.iter().filter(|_| at == At::Bench))
                            .find(|pk| top_passes(onto_piece, pk))
                            .map(|pk| pk.stack[0])
                    })
                    .ok_or_else(|| refused("no Pokémon to evolve".into()))?;
                Command::Evolve { card, onto }
            }
            Source::Action(Action::Tool | Action::Stadium) => {
                let card = in_hand(moved)?;
                if let Some(name) = state.print_of(card).and_then(|p| cards.of_print(p)) {
                    label = name.name.clone();
                }
                Command::PlayCard { card }
            }
            Source::Trainer(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| state.print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused("not in the hand".into()))?;
                Command::PlayCard { card }
            }
            Source::Ability {
                print,
                triggered: false,
            } => {
                // One of the print that hasn't used its Ability this turn, else the first.
                let used = abilities_used_this_turn(state);
                let of_print: Vec<Id> = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .filter(|pk| {
                        pk.stack
                            .last()
                            .is_some_and(|&id| state.print_of(id) == Some(print.as_str()))
                    })
                    .map(|pk| pk.stack[0])
                    .collect();
                let pokemon = of_print
                    .iter()
                    .find(|id| !used.contains(id))
                    .or(of_print.first())
                    .copied()
                    .ok_or_else(|| refused("not in play".into()))?;
                Command::UseAbility { pokemon }
            }
            // Fired by the turn's attachment of the card from the hand, onto the Active.
            // The Stadium in play, used.
            Source::Stadium(print) => {
                if !state
                    .stadium
                    .iter()
                    .any(|&id| state.print_of(id) == Some(print.as_str()))
                {
                    return Err(refused("not the Stadium in play".into()));
                }
                Command::UseStadium
            }
            Source::AttachTrigger(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| state.print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused("not in the hand".into()))?;
                let onto = target
                    .or_else(|| me.active.as_ref().map(|pk| pk.stack[0]))
                    .ok_or_else(|| refused("no Pokémon to attach to".into()))?;
                Command::AttachEnergy { card, onto }
            }
            Source::Ability { triggered: true, .. } => {
                return Err(refused(
                    "played by benching or evolving: not proposed by the map yet".into(),
                ));
            }
        };
        let play = MapPlay {
            way: label,
            moves: vec![Move::Command {
                command: command.clone(),
            }],
        };
        self.count(1);
        let mut at = s.clone();
        if let Err(reason) = at.submit(command) {
            return Err((None, format!("refused by the engine: {reason:?}")));
        }
        self.drive(way, at, play, 0, target)
    }

    /// Answers the play's choices until the player's next command: a mode by the entry's
    /// (`mode` of them used so far); a Pokémon or an attached card by the pieces the way takes
    /// from and serves (`fits`); a search's card by the piece it takes from; a discard by the
    /// piece it serves when that is the discard pile, else the cards the lookup knows least;
    /// any other by its first allowed answer. A chance step of the player's (a draw, the first
    /// search's `Prizes` chance) or a coin flip stops it: its groups (`chance::outcomes`) are
    /// valued in the ranking's order, the play going on from each. A refused answer drops the
    /// line.
    fn drive(
        &self,
        way: usize,
        mut s: Session<'c>,
        mut play: MapPlay,
        mut mode: usize,
        target: Option<Id>,
    ) -> Result<Driven<'c>, (Option<MapPlay>, String)> {
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let piece = |i: Option<usize>| i.map(|i| &self.map.pieces[i]);
        let moved = piece(w.moved);
        let served = &self.map.pieces[w.serves];
        loop {
            let picks = match s.pause().clone() {
                Pause::Commands(p) if p == self.player => return Ok(Driven::Commands(Box::new(s), play)),
                Pause::Choice(choice) if choice.player == self.player => match choice.kind {
                    ChoiceKind::Mode => match entry.modes.get(mode) {
                        Some(&m) if choice.options.contains(&Pick::Count(m)) => {
                            mode += 1;
                            vec![Pick::Count(m)]
                        }
                        _ => return Err((Some(play), "its mode isn't offered".into())),
                    },
                    ChoiceKind::Benched | ChoiceKind::Promote | ChoiceKind::InPlay | ChoiceKind::Attached => {
                        let wanted = choice
                            .options
                            .iter()
                            .find(|pick| self.fits(&s, choice.kind, pick, moved, served, w.to, target));
                        vec![wanted.unwrap_or(&choice.options[0]).clone()]
                    }
                    ChoiceKind::Search if matches!(moved, Some(Piece::InDeck(_) | Piece::InDiscard(_))) => {
                        self.picked(&s, &choice, moved, choice.min.max(1).min(choice.max))
                    }
                    ChoiceKind::Discard | ChoiceKind::RetreatCost if choice.only.is_empty() => {
                        let wanted = if matches!(served, Piece::InDiscard(_)) {
                            moved
                        } else {
                            None
                        };
                        self.picked(&s, &choice, wanted, choice.min)
                    }
                    ChoiceKind::RetreatCost if matches!(served, Piece::InDiscard(_)) => {
                        let group = moved.and_then(Piece::group);
                        let state = s.state();
                        let cards = s.card_data();
                        let passes = |pick: &Pick| match (pick, &group) {
                            (Pick::Card(id), Some(g)) => {
                                state.print_of(*id).is_some_and(|p| g.passes(cards, p))
                            }
                            _ => false,
                        };
                        let set = choice.only.iter().find(|set| set.iter().any(passes));
                        set.unwrap_or(&choice.only[0]).clone()
                    }
                    _ => match choice.only.first() {
                        Some(set) => set.clone(),
                        None => choice.options.iter().take(choice.min as usize).cloned().collect(),
                    },
                },
                Pause::Chance(chance) => {
                    let Some(outcomes) = chance::outcomes(self.map, &s, &chance, self.player) else {
                        return Err((Some(play), "a chance step the map doesn't value".into()));
                    };
                    return Ok(Driven::Chance(Step {
                        at: Rc::new(s),
                        outcomes,
                        way: Some(way),
                        mode,
                        target,
                        play,
                    }));
                }
                other => return Err((Some(play), format!("the engine stopped at {other:?}"))),
            };
            if let Err(reason) = s.answer(&picks) {
                return Err((Some(play), format!("answer refused by the engine: {reason:?}")));
            }
            play.moves.push(Move::Choice { picks });
        }
    }

    /// `count` of the choice's options (at least its minimum, at most its maximum): first
    /// those passing `wanted`'s cards, then those the lookup knows least (the fewest ways it
    /// is, then the fewest pieces met).
    fn picked(&self, s: &Session, choice: &Choice, wanted: Option<&Piece>, count: u32) -> Vec<Pick> {
        let state = s.state();
        let cards = s.card_data();
        let print = |pick: &Pick| match pick {
            Pick::Card(id) => state.print_of(*id).map(str::to_string),
            Pick::Print(p) => Some(p.clone()),
            _ => None,
        };
        let group = wanted.and_then(Piece::group);
        let rank = |pick: &Pick| {
            let p = print(pick);
            let passes = match (&group, &p) {
                (Some(g), Some(p)) => g.passes(cards, p),
                _ => false,
            };
            // The ways it is first, then the pieces it meets: a card that is a way is kept.
            let known = p
                .and_then(|p| self.map.lookup.get(&p))
                .map_or((0, 0), |l| (l.is.len(), l.meets.len()));
            (!passes, known)
        };
        let mut options: Vec<(usize, &Pick)> = choice.options.iter().enumerate().collect();
        options.sort_by_key(|(i, pick)| (rank(pick), *i));
        let count = count.max(choice.min).min(choice.max) as usize;
        if group.is_some() && options.first().is_none_or(|(_, pick)| rank(pick).0) {
            // Nothing passes: only the minimum.
            return options
                .into_iter()
                .take(choice.min as usize)
                .map(|(_, p)| p.clone())
                .collect();
        }
        options.into_iter().take(count).map(|(_, p)| p.clone()).collect()
    }

    /// Whether a pick of a Pokémon or an attached card is the one the way means: a Benched
    /// Pokémon passing the piece it takes from; for a card moved between Pokémon, a card
    /// passing that piece attached at its place, then a Pokémon at the place of the piece it
    /// serves, or where the way's move puts the card; with a `target` the engine found, that
    /// Pokémon.
    #[allow(clippy::too_many_arguments)]
    fn fits(
        &self,
        s: &Session,
        kind: ChoiceKind,
        pick: &Pick,
        moved: Option<&Piece>,
        served: &Piece,
        to: Spot,
        target: Option<Id>,
    ) -> bool {
        let Pick::Card(id) = pick else {
            return false;
        };
        if let (ChoiceKind::InPlay | ChoiceKind::Benched | ChoiceKind::Promote, Some(t)) = (kind, target) {
            return *id == t;
        }
        let state = s.state();
        let cards = s.card_data();
        let me = &state.players[self.player as usize];
        let passes = |p: Option<&Piece>, id: Id| {
            p.and_then(Piece::group)
                .is_some_and(|g| state.print_of(id).is_some_and(|print| g.passes(cards, print)))
        };
        let at = |place: At| -> Vec<&Pokemon> {
            match place {
                At::Active => me.active.iter().collect(),
                At::Bench => me.bench.iter().collect(),
                At::InPlay => me.active.iter().chain(&me.bench).collect(),
            }
        };
        match kind {
            ChoiceKind::Benched | ChoiceKind::Promote => me
                .bench
                .iter()
                .find(|pk| pk.stack.contains(id))
                .and_then(|pk| pk.stack.last())
                .is_some_and(|&top| passes(moved, top)),
            ChoiceKind::Attached => match moved {
                Some(Piece::Attached { to, .. }) => {
                    at(*to).iter().any(|pk| pk.attached.contains(id)) && passes(moved, *id)
                }
                _ => false,
            },
            ChoiceKind::InPlay => {
                let place = match (served, to) {
                    (Piece::Attached { to, .. } | Piece::Pokemon { at: to, .. }, _) => *to,
                    (_, Spot::OnBench) => At::Bench,
                    _ => At::Active,
                };
                at(place).iter().any(|pk| pk.stack.contains(id))
            }
            _ => false,
        }
    }
}
