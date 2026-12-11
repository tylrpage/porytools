//! The lines (ADR 0010, "The engine is asked"): from the goal piece down its ways, each way's
//! needs made first, then the way's play proposed to the engine, which decides. A refused play
//! drops the line (ADR 0007). With no draw on it a line is certain, so the first to make the
//! goal is taken.

use crate::engine::{ChoiceKind, Command, Pause, Pick, Session};
use crate::game::{Id, Player};
use crate::solver::Move;

use super::catalogue::{Action, Source};
use super::graph::Map;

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
    /// The way the line ends with.
    pub(crate) way: usize,
    pub(crate) plays: Vec<MapPlay>,
    /// `Ok`: the piece it serves holds after it; `Err`: why the line was dropped.
    pub(crate) end: Result<(), String>,
}

pub(crate) struct Lines<'m> {
    pub(crate) map: &'m Map,
    pub(crate) player: Player,
    /// Every line tried, in the order tried, for the dump.
    pub(crate) tried: Vec<Tried>,
}

impl<'m> Lines<'m> {
    /// The ways that make `piece` from `s`, each with the session after it and its plays, the
    /// map's order kept. A piece that holds is made with no play.
    pub(crate) fn make<'c>(
        &mut self,
        piece: usize,
        s: &Session<'c>,
        above: &mut Vec<usize>,
    ) -> Vec<(Session<'c>, Vec<MapPlay>)> {
        if self.map.pieces[piece].holds(s, self.player) {
            return vec![(s.clone(), Vec::new())];
        }
        if above.contains(&piece) {
            return Vec::new();
        }
        above.push(piece);
        let mut made = Vec::new();
        for &way in &self.map.ways_to[piece] {
            if let Some(m) = self.through(way, s, above) {
                made.push(m);
            }
        }
        above.pop();
        made
    }

    /// The way played from `s`, its needs made first (each by its shortest line).
    fn through<'c>(
        &mut self,
        way: usize,
        s: &Session<'c>,
        above: &mut Vec<usize>,
    ) -> Option<(Session<'c>, Vec<MapPlay>)> {
        let w = &self.map.ways[way];
        let mut at = s.clone();
        let mut plays = Vec::new();
        for &need in &w.needs {
            let mut made = self.make(need, &at, above);
            made.sort_by_key(|(_, p)| p.len());
            let Some((next, more)) = made.into_iter().next() else {
                self.tried.push(Tried {
                    way,
                    plays,
                    end: Err(format!("no line makes p{need}")),
                });
                return None;
            };
            at = next;
            plays.extend(more);
        }
        let drop = |lines: &mut Self, plays: Vec<MapPlay>, why: String| {
            lines.tried.push(Tried {
                way,
                plays,
                end: Err(why),
            });
            None
        };
        // A later need's line may have undone an earlier one: both lines are valued once
        // draws come (step 2); with none, the line is dropped.
        if let Some(&lost) = w
            .needs
            .iter()
            .find(|&&n| !self.map.pieces[n].holds(&at, self.player))
        {
            let why = format!("p{lost} no longer holds");
            return drop(self, plays, why);
        }
        match self.play(way, &mut at) {
            Ok(play) => plays.push(play),
            Err((play, why)) => {
                plays.extend(play);
                return drop(self, plays, why);
            }
        }
        if !self.map.pieces[w.serves].holds(&at, self.player) {
            return drop(self, plays, format!("p{} doesn't hold after it", w.serves));
        }
        self.tried.push(Tried {
            way,
            plays: plays.clone(),
            end: Ok(()),
        });
        Some((at, plays))
    }

    /// Proposes the way's play to the engine and answers its choices: a mode by the entry's,
    /// a Benched Pokémon by the piece the way takes it from, any other by its first allowed
    /// answer. A refused command or answer, or a chance step (not certain), drops the line.
    fn play(&self, way: usize, s: &mut Session) -> Result<MapPlay, (Option<MapPlay>, String)> {
        let w = &self.map.ways[way];
        let entry = &self.map.catalogue.entries[w.entry];
        let me = &s.state().players[self.player as usize];
        let moved = &self.map.pieces[w.moved];
        let cards = s.card_data();
        let fits = |id: Id| {
            s.state()
                .print_of(id)
                .is_some_and(|p| moved.group().is_some_and(|g| g.passes(cards, p)))
        };
        let label = self.map.way_name(way, cards);
        let refused = |why: String| (None, why);
        let command = match &entry.source {
            Source::Action(Action::Retreat) => {
                let to = me
                    .bench
                    .iter()
                    .find(|pk| pk.stack.last().is_some_and(|&id| fits(id)))
                    .map(|pk| pk.stack[0])
                    .ok_or_else(|| refused(format!("no Benched Pokémon for p{}", w.moved)))?;
                Command::Retreat { to }
            }
            Source::Trainer(print) => {
                let card = me
                    .hand
                    .iter()
                    .copied()
                    .find(|&id| s.state().print_of(id) == Some(print.as_str()))
                    .ok_or_else(|| refused("not in the hand".into()))?;
                Command::PlayCard { card }
            }
            Source::Ability {
                print,
                triggered: false,
            } => {
                let pokemon = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .find(|pk| {
                        pk.stack
                            .last()
                            .is_some_and(|&id| s.state().print_of(id) == Some(print.as_str()))
                    })
                    .map(|pk| pk.stack[0])
                    .ok_or_else(|| refused("not in play".into()))?;
                Command::UseAbility { pokemon }
            }
            Source::Ability { triggered: true, .. } | Source::AttachTrigger(_) => {
                return Err(refused(
                    "played by benching or attaching: not proposed by the map yet".into(),
                ));
            }
        };
        let mut play = MapPlay {
            way: label,
            moves: Vec::new(),
        };
        if let Err(reason) = s.submit(command.clone()) {
            return Err((None, format!("refused by the engine: {reason:?}")));
        }
        play.moves.push(Move::Command { command });
        let mut modes = entry.modes.iter();
        loop {
            let picks = match s.pause().clone() {
                Pause::Commands(p) if p == self.player => return Ok(play),
                Pause::Choice(choice) if choice.player == self.player => match choice.kind {
                    ChoiceKind::Mode => match modes.next() {
                        Some(&m) if choice.options.contains(&Pick::Count(m)) => vec![Pick::Count(m)],
                        _ => return Err((Some(play), "its mode isn't offered".into())),
                    },
                    ChoiceKind::Benched | ChoiceKind::Promote => {
                        let state = s.state();
                        let wanted = choice.options.iter().find(|pick| match pick {
                            Pick::Card(bottom) => state.players[self.player as usize]
                                .bench
                                .iter()
                                .find(|pk| pk.stack.first() == Some(bottom))
                                .and_then(|pk| pk.stack.last())
                                .is_some_and(|&top| {
                                    state
                                        .print_of(top)
                                        .is_some_and(|p| moved.group().is_some_and(|g| g.passes(cards, p)))
                                }),
                            _ => false,
                        });
                        vec![wanted.unwrap_or(&choice.options[0]).clone()]
                    }
                    _ => match choice.only.first() {
                        Some(set) => set.clone(),
                        None => choice.options.iter().take(choice.min as usize).cloned().collect(),
                    },
                },
                Pause::Chance(_) => return Err((Some(play), "a chance step: not certain".into())),
                other => return Err((Some(play), format!("the engine stopped at {other:?}"))),
            };
            if let Err(reason) = s.answer(&picks) {
                return Err((Some(play), format!("answer refused by the engine: {reason:?}")));
            }
            play.moves.push(Move::Choice { picks });
        }
    }
}
