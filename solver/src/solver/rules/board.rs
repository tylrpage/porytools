//! The board rules of the In play and Active pieces on the one loop (ticket M6b 16,
//! `docs/solver.md`, "One model: goal parts declare pieces"). A piece's **ways** are the
//! goal's alternatives beside its `or`s: how X gets into play (from the hand, benched or
//! evolved: `Put::Plain`; Rare Candy: `Put::Candy`) and, for the Active Spot, how it gets
//! there (already, evolving the Active: `Move::Stay`; a switching card; the retreat). Each draw
//! group chooses again among them (`Rules::chosen_again`).
//!
//! A way's needs are the cards it still wants in the hand, read from the board at each step
//! (`Rules::needs_now`): the getting rules find them like any card a way needs. The board
//! rules play them as soon as they can, before any getting rule and before a shuffle (a play
//! toward a piece is never held back through one); where two plays toward the piece compete
//! (which of two Pokémon to evolve, which Basic to bench), each is an option, valued.
//!
//! What they read is in the view (`docs/solver.md`, "Exactness"): the board, the turn's
//! facts, and the cards of the ways in the hand, all tracked by the pieces' draw groups
//! (`attack.rs`, `Rules::tracked`).

use crate::card_data::{Card, Kind};
use crate::cards;
use crate::engine::continuous;
use crate::engine::{ChoiceKind, Command, Effect, Pick, Session};
use crate::game::queries::{energy_attached_this_turn, retreated_this_turn};
use crate::game::{Id, Print};

use super::super::attack::{rare_candy, switching};
use super::super::pieces::{self, Need};
use super::super::{CardGroup, Goal, Place};
use super::{Decision, Rules, Step};

/// A way of an In play piece: how X gets into play and, for the Active Spot, there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Way<'g> {
    pub(super) x: &'g CardGroup,
    pub(super) place: Place,
    pub(super) put: Put,
    pub(super) moved: Move,
}

/// How X gets into play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Put {
    /// A Basic X benched, or X evolving a Pokémon in play.
    Plain,
    /// Rare Candy evolving a Basic in play into X.
    Candy,
}

/// How X gets into the Active Spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    /// The part doesn't need the Active Spot.
    None,
    /// X Active already, or put onto the Active Pokémon.
    Stay,
    /// A switching card from the hand.
    Switch,
    /// The Active's retreat, after the turn's attachment onto it when it needs one more unit.
    Retreat,
}

/// The cards of the decklist the ways read, as groups the needs can name.
#[derive(Default)]
pub(super) struct WayCards {
    pub(super) candy: CardGroup,
    pub(super) switch: CardGroup,
    pub(super) energy: CardGroup,
}

impl WayCards {
    pub(super) fn of(cards: &crate::card_data::Cards, decklist: &[(Print, u32)]) -> WayCards {
        let mut out = WayCards::default();
        for (print, _) in decklist {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            if rare_candy(card) {
                out.candy.prints.push(print.clone());
            }
            if switching(card) {
                out.switch.prints.push(print.clone());
            }
            if card.kind == Kind::Energy && cards::attach_script(card).is_none() {
                out.energy.prints.push(print.clone());
            }
        }
        out
    }
}

/// The goal's alternatives with the In play pieces' ways spread out: each the In hand needs and
/// at most one way (an `and` holds one In play part, `attack::covers`). `None` for a goal with
/// another part.
pub(super) fn alternatives<'g>(
    goal: &'g Goal,
    ways: &WayCards,
) -> Option<Vec<(Vec<Need<'g>>, Option<Way<'g>>)>> {
    Some(match goal {
        Goal::InHand { .. } => {
            let needs = pieces::alternatives(goal)?;
            needs.iter().map(|p| (pieces::needs(p), None)).collect()
        }
        Goal::InPlay {
            cards: x,
            place,
            at_least: 1,
        } => {
            let mut puts = vec![Put::Plain];
            if !ways.candy.prints.is_empty() {
                puts.push(Put::Candy);
            }
            let moves = match place {
                Place::Active => {
                    let mut moves = vec![Move::Stay];
                    if !ways.switch.prints.is_empty() {
                        moves.push(Move::Switch);
                    }
                    moves.push(Move::Retreat);
                    moves
                }
                _ => vec![Move::None],
            };
            let mut out = Vec::new();
            for &put in &puts {
                for &moved in &moves {
                    out.push((
                        Vec::new(),
                        Some(Way {
                            x,
                            place: *place,
                            put,
                            moved,
                        }),
                    ));
                }
            }
            out
        }
        Goal::Or { parts } => {
            let mut all = Vec::new();
            for part in parts {
                all.extend(alternatives(part, ways)?);
            }
            all
        }
        Goal::And { parts } => {
            let mut all: Vec<(Vec<Need<'g>>, Option<Way<'g>>)> = vec![(Vec::new(), None)];
            for part in parts {
                let alts = alternatives(part, ways)?;
                let mut next = Vec::new();
                for (needs, way) in &all {
                    for (more, other) in &alts {
                        if way.is_some() && other.is_some() {
                            return None;
                        }
                        let mut both = needs.clone();
                        both.extend(more.iter().copied());
                        next.push((both, way.or(*other)));
                    }
                }
                all = next;
            }
            all
        }
        _ => return None,
    })
}

/// One of the player's Pokémon in play: its bottom card, its top card, whether Active.
struct InPlay<'s> {
    bottom: Id,
    top: &'s Card,
    top_print: &'s str,
    active: bool,
}

impl Rules<'_, '_> {
    /// The way the line being worked out goes for, if the goal has In play pieces.
    pub(super) fn way(&self) -> Option<Way<'_>> {
        self.board.as_ref()?.alternatives.get(self.alternative.get())?.1
    }

    /// What the line's alternative needs now: its In hand needs, and its way's cards still
    /// wanted in the hand, read from the board. With no In play piece, `needs` as given.
    pub(super) fn needs_now<'a>(&'a self, s: &Session, needs: &[Need<'a>]) -> Vec<Need<'a>> {
        let Some(board) = self.board.as_ref() else {
            return needs.to_vec();
        };
        let Some((hand, way)) = board.alternatives.get(self.alternative.get()) else {
            return needs.to_vec();
        };
        let mut out = hand.clone();
        let Some(way) = way else {
            return out;
        };
        if self.x_placed(s, way).is_none() {
            out.push(Need {
                cards: way.x,
                count: 1,
            });
            if way.put == Put::Candy {
                out.push(Need {
                    cards: &board.cards.candy,
                    count: 1,
                });
            }
        }
        if way.place == Place::Active && !self.x_active(s, way) {
            match way.moved {
                Move::Switch => out.push(Need {
                    cards: &board.cards.switch,
                    count: 1,
                }),
                Move::Retreat if self.retreat_short(s) == Some(1) => out.push(Need {
                    cards: &board.cards.energy,
                    count: 1,
                }),
                _ => {}
            }
        }
        out
    }

    fn in_play<'s>(&self, s: &'s Session) -> Vec<InPlay<'s>> {
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        me.active
            .iter()
            .map(|pk| (pk, true))
            .chain(me.bench.iter().map(|pk| (pk, false)))
            .filter_map(|(pk, active)| {
                let top = *pk.stack.last()?;
                Some(InPlay {
                    bottom: pk.stack[0],
                    top: s.card(top)?,
                    top_print: state.print_of(top)?,
                    active,
                })
            })
            .collect()
    }

    /// Whether the card can be X.
    fn is_x(&self, way: &Way, print: &str, card: &Card) -> bool {
        card.kind == Kind::Pokemon && super::names(way.x, print, card)
    }

    /// Whether X may be here: a Bench part's X on the Bench, a Stay way's in the Active Spot.
    fn place_allows(way: &Way, active: bool) -> bool {
        match (way.place, way.moved) {
            (Place::Bench, _) => !active,
            (_, Move::Stay) => active,
            _ => true,
        }
    }

    /// An X in play where the way wants it (the In play piece met): its bottom card.
    fn x_placed(&self, s: &Session, way: &Way) -> Option<Id> {
        self.in_play(s)
            .into_iter()
            .find(|pk| self.is_x(way, pk.top_print, pk.top) && Self::place_allows(way, pk.active))
            .map(|pk| pk.bottom)
    }

    fn x_active(&self, s: &Session, way: &Way) -> bool {
        self.in_play(s)
            .iter()
            .any(|pk| pk.active && self.is_x(way, pk.top_print, pk.top))
    }

    /// The units of Energy the Active is short of for its Retreat Cost; `None` once the turn's
    /// retreat is made.
    fn retreat_short(&self, s: &Session) -> Option<u32> {
        let state = s.state();
        let player = self.search.player;
        if retreated_this_turn(state, player) {
            return None;
        }
        let me = &state.players[player as usize];
        let pk = me.active.as_ref()?;
        let holder = s.card(*pk.stack.last()?)?;
        let units: u32 = pk
            .attached
            .iter()
            .filter_map(|&id| s.card(id))
            .map(|card| cards::energy_provided(card, holder).len() as u32)
            .sum();
        Some(continuous::retreat_cost(s, player).saturating_sub(units))
    }

    /// The board rules at one of the player's decisions: the plays toward the way's piece the
    /// engine allows now. One is played; several (which Pokémon to evolve, which card to
    /// bench) are each an option, valued. None: the getting rules go on.
    pub(super) fn board_play(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
    ) -> Result<Option<Decision>, crate::solver::SolveError> {
        let Some(way) = self.way() else {
            return Ok(None);
        };
        if self.dead(s, &way) {
            return Ok(Some(Decision::End));
        }
        let commands = self.board_commands(s, &way);
        Ok(match commands.len() {
            0 => None,
            1 => Some(Decision::Play(commands[0].clone())),
            _ => Some(self.best_option(s, needs, kept, "", commands.into_iter().map(Step::Command))?),
        })
    }

    /// Whether the way has no way left: X can't be put where it wants it (nothing in play it
    /// can evolve now, no room for a Basic X, an Active that can't become X for a Stay way), or
    /// the Active can't retreat this turn. Read from the board, the turn's facts and the
    /// decklist.
    fn dead(&self, s: &Session, way: &Way) -> bool {
        let state = s.state();
        let player = self.search.player;
        let cards = self.search.cards;
        let decklist = s.record().start.players[player as usize]
            .deck
            .contents
            .clone()
            .unwrap_or_default();
        let xs: Vec<&Card> = decklist
            .iter()
            .filter_map(|(print, _)| cards.of_print(print).filter(|card| self.is_x(way, print, card)))
            .collect();
        if self.x_placed(s, way).is_none() {
            let in_play = self.in_play(s);
            let can_put = match way.put {
                Put::Plain => {
                    let room = state.players[player as usize].bench.len()
                        < crate::game::queries::bench_limit(state, player);
                    (way.moved != Move::Stay && room && xs.iter().any(|c| c.is_basic_pokemon()))
                        || in_play.iter().any(|pk| {
                            Self::place_allows(way, pk.active)
                                && s.can_evolve_now(pk.bottom)
                                && xs
                                    .iter()
                                    .any(|c| c.evolves_from.as_deref() == Some(pk.top.name.as_str()))
                        })
                }
                Put::Candy => in_play.iter().any(|pk| {
                    Self::place_allows(way, pk.active)
                        && pk.top.is_basic_pokemon()
                        && s.can_evolve_now(pk.bottom)
                        && xs
                            .iter()
                            .any(|c| crate::engine::skips_stage_1(cards, c, &pk.top.name))
                }),
            };
            if !can_put {
                return true;
            }
        }
        if way.place == Place::Active && way.moved == Move::Retreat && !self.x_active(s, way) {
            return match self.retreat_short(s) {
                None => true,
                Some(0) => false,
                Some(short) => {
                    let holder = state.players[player as usize]
                        .active
                        .as_ref()
                        .and_then(|pk| s.card(*pk.stack.last()?));
                    energy_attached_this_turn(state, player)
                        || !holder.is_some_and(|holder| {
                            decklist.iter().any(|(print, _)| {
                                cards.of_print(print).is_some_and(|card| {
                                    card.kind == Kind::Energy
                                        && cards::attach_script(card).is_none()
                                        && cards::energy_provided(card, holder).len() as u32 >= short
                                })
                            })
                        })
                }
            };
        }
        false
    }

    fn board_commands(&self, s: &Session, way: &Way) -> Vec<Command> {
        let state = s.state();
        let legal = self.legal(s);
        let hand = &state.players[self.search.player as usize].hand;
        let card_of = |id: Id| Some((state.print_of(id)?, s.card(id)?));
        let mut commands: Vec<Command> = Vec::new();
        let mut seen: Vec<(Print, Print, bool)> = Vec::new();
        if self.x_placed(s, way).is_none() {
            let in_play = self.in_play(s);
            match way.put {
                Put::Plain => {
                    for &id in hand {
                        let Some((print, card)) = card_of(id) else {
                            continue;
                        };
                        if !self.is_x(way, print, card) {
                            continue;
                        }
                        let bench = Command::PlayBasic { card: id };
                        let key = (print.to_string(), String::new(), false);
                        // Benched, X isn't Active: not for a Stay way.
                        if way.moved != Move::Stay && legal.contains(&bench) && !seen.contains(&key) {
                            seen.push(key);
                            commands.push(bench);
                        }
                        for pk in &in_play {
                            if !Self::place_allows(way, pk.active) {
                                continue;
                            }
                            let evolve = Command::Evolve {
                                card: id,
                                onto: pk.bottom,
                            };
                            let key = (print.to_string(), pk.top_print.to_string(), pk.active);
                            if legal.contains(&evolve) && !seen.contains(&key) {
                                seen.push(key);
                                commands.push(evolve);
                            }
                        }
                    }
                }
                Put::Candy => {
                    let stage_2 = hand.iter().any(|&id| {
                        card_of(id).is_some_and(|(print, card)| {
                            self.is_x(way, print, card)
                                && in_play.iter().any(|pk| {
                                    Self::place_allows(way, pk.active)
                                        && pk.top.is_basic_pokemon()
                                        && s.can_evolve_now(pk.bottom)
                                        && crate::engine::skips_stage_1(self.search.cards, card, &pk.top.name)
                                })
                        })
                    });
                    let candy = hand.iter().copied().find(|&id| {
                        card_of(id).is_some_and(|(_, card)| rare_candy(card))
                            && legal.contains(&Command::PlayCard { card: id })
                    });
                    if let (true, Some(card)) = (stage_2, candy) {
                        commands.push(Command::PlayCard { card });
                    }
                }
            }
            if !commands.is_empty() || way.place != Place::Active {
                return commands;
            }
        }
        if way.place != Place::Active || self.x_active(s, way) {
            return commands;
        }
        let x = self
            .in_play(s)
            .into_iter()
            .find(|pk| !pk.active && self.is_x(way, pk.top_print, pk.top))
            .map(|pk| pk.bottom);
        match way.moved {
            Move::Switch => {
                if x.is_some()
                    && let Some(card) = hand.iter().copied().find(|&id| {
                        card_of(id).is_some_and(|(_, card)| switching(card))
                            && legal.contains(&Command::PlayCard { card: id })
                    })
                {
                    commands.push(Command::PlayCard { card });
                }
            }
            Move::Retreat => {
                if self.retreat_short(s) == Some(0)
                    && let Some(to) = x
                    && legal.contains(&Command::Retreat { to })
                {
                    commands.push(Command::Retreat { to });
                }
            }
            Move::None | Move::Stay => {}
        }
        if !commands.is_empty() {
            return commands;
        }
        // The attachment the retreat needs is a play toward the Active piece, whichever way the
        // line goes for (no other use of the attachment is read): made as soon as it can be, X
        // in play or not, never held through a shuffle (`docs/solver.md`, "Board plays before
        // a shuffle"; the pieces' draw groups count an Energy in the hand as attached).
        if let Some(short @ 1..) = self.retreat_short(s)
            && !energy_attached_this_turn(state, self.search.player)
        {
            let me = &state.players[self.search.player as usize];
            let (Some(active), Some(holder)) = (
                me.active.as_ref(),
                me.active.as_ref().and_then(|pk| s.card(*pk.stack.last()?)),
            ) else {
                return commands;
            };
            let energy = hand.iter().copied().find(|&id| {
                card_of(id).is_some_and(|(_, card)| {
                    card.kind == Kind::Energy
                        && cards::attach_script(card).is_none()
                        && cards::energy_provided(card, holder).len() as u32 >= short
                }) && legal.contains(&Command::AttachEnergy {
                    card: id,
                    onto: active.stack[0],
                })
            });
            if let Some(card) = energy {
                commands.push(Command::AttachEnergy {
                    card,
                    onto: active.stack[0],
                });
            }
        }
        commands
    }

    /// The board rules' answer to a choice of a play toward the way's piece: X where a Benched
    /// Pokémon is asked (Switch), the Basic Rare Candy evolves and the Stage 2 it takes, a
    /// switching mode, the first set that pays the Retreat Cost. None: the getting rules
    /// answer it.
    pub(super) fn board_answer(
        &self,
        s: &Session,
        choice: &crate::engine::Choice,
        playing: &str,
    ) -> Option<Vec<Pick>> {
        let first = || match choice.only.first() {
            Some(only) => only.clone(),
            None => choice.options.iter().take(choice.min as usize).cloned().collect(),
        };
        if choice.kind == ChoiceKind::RetreatCost {
            return Some(first());
        }
        let way = self.way()?;
        let state = s.state();
        let in_play = self.in_play(s);
        let pick = match choice.kind {
            ChoiceKind::Benched | ChoiceKind::Promote => in_play
                .iter()
                .find(|pk| !pk.active && self.is_x(&way, pk.top_print, pk.top))
                .map(|pk| Pick::Card(pk.bottom))
                .filter(|p| choice.options.contains(p)),
            ChoiceKind::InPlay => {
                let hand = &state.players[self.search.player as usize].hand;
                let stage_2s: Vec<&Card> = hand
                    .iter()
                    .filter_map(|&id| Some((state.print_of(id)?, s.card(id)?)))
                    .filter(|(print, card)| self.is_x(&way, print, card))
                    .map(|(_, card)| card)
                    .collect();
                let mut fitting: Vec<&InPlay> = in_play
                    .iter()
                    .filter(|pk| {
                        Self::place_allows(&way, pk.active)
                            && choice.options.contains(&Pick::Card(pk.bottom))
                            && stage_2s
                                .iter()
                                .any(|c| crate::engine::skips_stage_1(self.search.cards, c, &pk.top.name))
                    })
                    .collect();
                // The Active only when the way needs it there.
                fitting.sort_by_key(|pk| pk.active != (way.moved == Move::Stay));
                fitting.first().map(|pk| Pick::Card(pk.bottom))
            }
            ChoiceKind::Evolution => choice
                .options
                .iter()
                .find(|o| match o {
                    Pick::Card(id) => state
                        .print_of(*id)
                        .zip(s.card(*id))
                        .is_some_and(|(print, card)| self.is_x(&way, print, card)),
                    Pick::Print(print) => self
                        .search
                        .cards
                        .of_print(print)
                        .is_some_and(|card| self.is_x(&way, print, card)),
                    _ => false,
                })
                .cloned(),
            ChoiceKind::Mode => {
                let card = self.search.cards.named(playing).into_iter().next()?;
                let script = cards::of(&card.id)?.effect.script()?;
                let modes = script.steps.iter().find_map(|e| match e {
                    Effect::Modes(modes) => Some(modes),
                    _ => None,
                })?;
                let i = modes
                    .iter()
                    .position(|mode| mode.iter().any(|e| e.walk().any(|f| f.switches_your_active)))?;
                Some(Pick::Count(i as u32)).filter(|p| choice.options.contains(p))
            }
            _ => return None,
        };
        Some(match pick {
            Some(pick) if choice.max >= 1 && choice.allows(std::slice::from_ref(&pick)) => vec![pick],
            _ => first(),
        })
    }
}
