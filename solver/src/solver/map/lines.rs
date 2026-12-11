//! The lines (ADR 0010, "The engine is asked"): from the goal piece down its ways, each way's
//! needs made first, then the way's play proposed to the engine, which decides. A refused play
//! drops the line (ADR 0007). With no draw on it a line is certain, so the first to make the
//! goal is taken. A way whose play leaves its piece short (one Energy of a Retreat Cost of
//! two) is followed by the piece's other ways from there, each way once. A way to a piece the
//! engine works out (the Retreat Cost paid) is played with the card and place the engine found
//! bring it nearer on a copy of the position (`Map::nearer`), and dropped when none does.

use crate::engine::{ChoiceKind, Command, Pause, Pick, Put, Session};
use crate::game::state::Pokemon;
use crate::game::{Id, Player};
use crate::solver::Move;

use super::catalogue::{Action, Source};
use super::graph::{At, Map, Piece};
use crate::solver::facts::Spot;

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
    /// `Ok(true)`: the piece it serves holds after it; `Ok(false)`: played, the piece still
    /// short, the piece's other ways follow; `Err`: why the line was dropped.
    pub(crate) end: Result<bool, String>,
}

/// A way played: the session after it, its plays, and whether the piece it serves holds.
type Through<'c> = (Session<'c>, Vec<MapPlay>, bool);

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
        self.ways_after(piece, s, Vec::new(), 0, above, &mut made);
        above.pop();
        made
    }

    /// Each way to `piece` from the `from`th on, played from `s` after `plays`: one that makes
    /// the piece is a line made; one that leaves it short goes on with the ways after it in the
    /// map's order (each set of ways tried once, in that order).
    fn ways_after<'c>(
        &mut self,
        piece: usize,
        s: &Session<'c>,
        plays: Vec<MapPlay>,
        from: usize,
        above: &mut Vec<usize>,
        made: &mut Vec<(Session<'c>, Vec<MapPlay>)>,
    ) {
        let ways = &self.map.ways_to[piece];
        for (i, &way) in ways.iter().enumerate().skip(from) {
            let Some((at, more, holds)) = self.through(way, s, above) else {
                continue;
            };
            let mut line = plays.clone();
            line.extend(more);
            if holds {
                made.push((at, line));
            } else {
                self.ways_after(piece, &at, line, i + 1, above, made);
            }
        }
    }

    /// The way played from `s`, its needs made first (each by its shortest line).
    fn through<'c>(&mut self, way: usize, s: &Session<'c>, above: &mut Vec<usize>) -> Option<Through<'c>> {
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
        let chosen = if self.map.pieces[w.serves].judged_by_engine() {
            match self.map.nearer(way, &at, self.player) {
                Some(chosen) => Some(chosen),
                None => {
                    let why = format!(
                        "on a copy with the card put into play, p{} is no nearer",
                        w.serves
                    );
                    return drop(self, plays, why);
                }
            }
        } else {
            None
        };
        match self.play(way, chosen, &mut at) {
            Ok(play) => plays.push(play),
            Err((play, why)) => {
                plays.extend(play);
                return drop(self, plays, why);
            }
        }
        let holds = self.map.pieces[w.serves].holds(&at, self.player);
        self.tried.push(Tried {
            way,
            plays: plays.clone(),
            end: Ok(holds),
        });
        Some((at, plays, holds))
    }

    /// Proposes the way's play to the engine and answers its choices: a mode by the entry's,
    /// a Pokémon or an attached card by the pieces the way takes from and serves, any other by
    /// its first allowed answer; with `chosen` (a way to a piece judged by the engine), the
    /// card and the place the engine found. A refused command or answer, or a chance step
    /// (not certain), drops the line.
    fn play(
        &self,
        way: usize,
        chosen: Option<(Id, Put)>,
        s: &mut Session,
    ) -> Result<MapPlay, (Option<MapPlay>, String)> {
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
            _ => None,
        };
        let refused = |why: String| (None, why);
        let command = match &entry.source {
            Source::Action(Action::Retreat) => {
                let to = me
                    .bench
                    .iter()
                    .find(|pk| top_passes(moved, pk))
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
                let pokemon = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .find(|pk| {
                        pk.stack
                            .last()
                            .is_some_and(|&id| state.print_of(id) == Some(print.as_str()))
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
                    ChoiceKind::Benched | ChoiceKind::Promote | ChoiceKind::InPlay | ChoiceKind::Attached => {
                        let wanted = choice
                            .options
                            .iter()
                            .find(|pick| self.fits(s, choice.kind, pick, moved, served, w.to, target));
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
        if let (ChoiceKind::InPlay, Some(t)) = (kind, target) {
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
