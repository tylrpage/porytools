//! The Can attack line rules with no draw (ticket M6b 08, `docs/solver.md`, "Can attack goal
//! (M6b)"). The goal turns into missing pieces (the Pokémon X in the Active Spot, the Energy it
//! is short of for the attack), each with ways read from the card files by DSL word (the
//! effect facts, `facts.rs`), never by card name. A way a fact of the turn rules out is
//! pruned: it makes no plan and no out. A plan picks one way per piece within the turn's
//! shared limits (the one manual attachment, the one retreat, the Supporter), and the engine
//! plays and checks it: searches first, then accelerations onto X on the Bench, then X into
//! the Active Spot, then the manual attachment onto X last, so an attach trigger's draw comes
//! after everything else.
//!
//! Scope: Can attack parts (alone or in an `or`), the prizes known (after the player's first
//! deck search), X in play or a Basic X in the hand to bench. No draw is played: a line that
//! needs one is a missed line (M6b 10). A candidate whose piece has no way left gives 0% at
//! once, and when every candidate has one the answer names it. "Nothing stops it" has no ways
//! yet (M6b 11): a stopped candidate (Asleep, Paralyzed, a lockout on the attack) makes no
//! plan, and a 0% answer with one is not covered rather than a claim of no way.

use std::cell::{Cell, RefCell};

use crate::card_data::{Card, Kind};
use crate::cards::{self, CardEffect, Script, Status, Unit};
use crate::engine::continuous;
use crate::engine::{
    ChanceKind, Choice, ChoiceKind, Command, Effect, Filter, Outcome, Pause, Pick, Session, Type,
};
use crate::game::action::{ConditionKind, Zone};
use crate::game::queries::{energy_attached_this_turn, retreated_this_turn, supporter_played_this_turn};
use crate::game::{Id, Player, Print};

use super::facts;
use super::line::{ChanceStep, LineStep, NoWay, OptionPlay, Others, Piece, Skip};
use super::outs::{Out, OutKind, OutPlace, Outs};
use super::report::Annex;
use super::rules::{Played, Step, chain, known_deck, one_or_options, play_step};
use super::{Goal, Search, SolveError};

/// Whether these rules answer the goal: a Can attack part, or an `or` of them.
pub(super) fn covers(goal: &Goal) -> bool {
    match goal {
        Goal::CanAttack { .. } => true,
        Goal::Or { parts } => !parts.is_empty() && parts.iter().all(covers),
        _ => false,
    }
}

/// The goal's alternatives: each Can attack part, by the Pokémon's name and the attack's.
fn alternatives(goal: &Goal) -> Vec<(&str, &str)> {
    match goal {
        Goal::CanAttack { pokemon, attack } => vec![(pokemon.as_str(), attack.as_str())],
        Goal::Or { parts } => parts.iter().flat_map(alternatives).collect(),
        _ => Vec::new(),
    }
}

/// The rules' answer.
pub(super) struct Answer {
    pub root: LineStep,
    pub outs: Outs,
    pub no_way: Option<Box<NoWay>>,
    pub skipped: Vec<Skip>,
    pub positions: u64,
}

/// The rules' answer from `s`, the goal not holding there.
pub(super) fn answer<'c>(search: &Search<'c>, s: &Session<'c>) -> Result<Answer, SolveError> {
    let player = search.player;
    if s.state().players[player as usize].deck.contents.is_none() {
        return Err(SolveError::NotCovered);
    }
    let rules = Rules {
        search,
        player,
        skipped: RefCell::new(Vec::new()),
        positions: Cell::new(0),
    };
    let mut best: Option<LineStep> = None;
    let mut outs: Vec<Out> = Vec::new();
    let mut no_way = None;
    let mut stopped = false;
    let mut any_way = false;
    for (pokemon, attack) in alternatives(search.goal) {
        let alt = rules.alternative(s, pokemon, attack)?;
        stopped |= alt.stopped;
        for out in alt.outs {
            if !outs.iter().any(|o| o.print == out.print && o.place == out.place) {
                outs.push(out);
            }
        }
        match alt.line {
            Some(line) => {
                any_way = true;
                if best.as_ref().is_none_or(|b| line.odds() > b.odds()) {
                    best = Some(line);
                }
            }
            None => no_way = no_way.or(alt.no_way),
        }
    }
    let odds = best.as_ref().map_or(0.0, LineStep::odds);
    if odds == 0.0 && stopped {
        return Err(SolveError::NotCovered);
    }
    let root = match best {
        Some(line) if odds > 0.0 => line,
        _ => LineStep::End { reached: false },
    };
    let order = |place: OutPlace| match place {
        OutPlace::Deck => 0,
        OutPlace::Hand => 1,
        OutPlace::Play => 2,
    };
    let decklist = rules.decklist(s);
    let position = |print: &Print| decklist.iter().position(|p| p == print).unwrap_or(usize::MAX);
    outs.sort_by_key(|o| (order(o.place), o.kind, position(&o.print)));
    Ok(Answer {
        root,
        outs: Outs { outs },
        no_way: if any_way { None } else { no_way.map(Box::new) },
        skipped: rules.skipped.take(),
        positions: rules.positions.get(),
    })
}

struct Rules<'r, 'c> {
    search: &'r Search<'c>,
    player: Player,
    /// The plans dropped because the engine refused one of their choices (ADR 0007).
    skipped: RefCell<Vec<Skip>>,
    positions: Cell<u64>,
}

/// One alternative's answer.
struct Alternative {
    /// The best line, or none when every candidate has a piece with no way left.
    line: Option<LineStep>,
    outs: Vec<Out>,
    /// The first candidate's piece with no way left.
    no_way: Option<NoWay>,
    /// Some candidate is stopped (M6b 11's piece).
    stopped: bool,
}

/// A Pokémon that can be X: one in play, or a Basic in the hand once benched.
struct Candidate<'c> {
    /// The session with X in play.
    at: Session<'c>,
    /// The steps that put it there (benching it), with their nodes.
    prefix: Vec<Played>,
    /// Its bottom card.
    x: Id,
    /// The attack's position on its top card.
    position: u8,
}

/// The pieces of a candidate that may be missing.
struct Pieces {
    active: bool,
    /// The units of Energy it is short of for the attack's cost.
    short: u32,
    /// Something stops the attack ("nothing stops it", M6b 11).
    stopped: bool,
}

/// What the turn so far rules out, for every candidate: facts no later play undoes.
struct Turn {
    attach_unused: bool,
    retreated: bool,
    supporter_played: bool,
    /// A card of the decklist can attach Energy by its effect (a Trainer or an Ability).
    accelerates: bool,
}

/// How X gets into the Active Spot.
#[derive(Clone)]
enum ActiveWay {
    Already,
    /// Retreat, first attaching this Energy card to the Active when it needs it.
    Retreat(Option<Id>),
    /// A switching card in the hand.
    Switch(Command),
    /// A search that finds a switching card in the deck, then that card.
    SearchSwitch(Command, Print),
}

/// The manual attachment onto X.
#[derive(Clone)]
enum EnergyWay {
    Nothing,
    Attach(Id),
    /// A search that finds an Energy card in the deck, then attaching it.
    SearchAttach(Command, Print),
}

#[derive(Clone)]
struct Plan {
    active: ActiveWay,
    energy: EnergyWay,
    /// Play the effects that attach Energy onto X while it is on the Bench.
    accelerate: bool,
}

/// What a plan's choices are answered by.
#[derive(Clone, Default)]
struct Ctx {
    x: Id,
    position: u8,
    /// The card a search being answered is for.
    find: Option<Print>,
    /// The card being played (a "Choose 1" takes its switching mode).
    playing: Option<Id>,
    /// Cards the plan still needs: never discarded.
    keep: Vec<Id>,
}

impl<'c> Rules<'_, 'c> {
    /// The prints of the player's decklist, in its order.
    fn decklist(&self, s: &Session) -> Vec<Print> {
        s.record().start.players[self.player as usize]
            .deck
            .contents
            .iter()
            .flatten()
            .map(|(p, _)| p.clone())
            .collect()
    }

    fn alternative(&self, s: &Session<'c>, pokemon: &str, attack: &str) -> Result<Alternative, SolveError> {
        let candidates = self.candidates(s, pokemon, attack)?;
        // X not in play, no Basic X to bench: the In play piece (M6b 09).
        if candidates.is_empty() {
            return Err(SolveError::NotCovered);
        }
        let turn = self.turn(s);
        let mut alt = Alternative {
            line: None,
            outs: Vec::new(),
            no_way: None,
            stopped: false,
        };
        let mut lines: Vec<(OptionPlay, Print, LineStep)> = Vec::new();
        for c in &candidates {
            let pieces = self.pieces(&c.at, c.x, c.position, attack);
            if pieces.stopped {
                alt.stopped = true;
                continue;
            }
            let ways = self.ways(&c.at, c, &pieces, &turn);
            if let Some(piece) = ways.no_way.clone() {
                alt.no_way = alt.no_way.or(Some(NoWay {
                    pokemon: pokemon.to_string(),
                    piece,
                }));
                continue;
            }
            for out in ways.outs.iter() {
                if !alt
                    .outs
                    .iter()
                    .any(|o| o.print == out.print && o.place == out.place)
                {
                    alt.outs.push(out.clone());
                }
            }
            for group in self.plans(&c.at, c, &pieces, &ways) {
                let mut best: Option<LineStep> = None;
                for plan in group {
                    let Some(line) = self.plan_line(c, &plan)? else {
                        continue;
                    };
                    if best.as_ref().is_none_or(|b| line.odds() > b.odds()) {
                        best = Some(line);
                    }
                }
                if let Some(line) = best {
                    let (play, print) = first_play(s, &line);
                    if !lines.iter().any(|(_, _, l)| *l == line) {
                        lines.push((play, print, line));
                    }
                }
            }
            // A candidate with a way left: the alternative has a line, if only to 0%.
            alt.line.get_or_insert(LineStep::End { reached: false });
        }
        if !lines.is_empty() {
            alt.line = Some(one_or_options(lines));
        }
        Ok(alt)
    }

    /// Each Pokémon that can be X: the player's Pokémon in play named `pokemon` with the
    /// attack on its top card, then each Basic of that name in the hand (one per print), benched.
    fn candidates(
        &self,
        s: &Session<'c>,
        pokemon: &str,
        attack: &str,
    ) -> Result<Vec<Candidate<'c>>, SolveError> {
        let me = &s.state().players[self.player as usize];
        let position = |card: &Card| {
            card.attacks
                .iter()
                .position(|a| a.name == attack)
                .map(|i| i as u8)
        };
        let mut out = Vec::new();
        for pk in me.active.iter().chain(&me.bench) {
            let Some(top) = pk.stack.last().and_then(|&id| s.card(id)) else {
                continue;
            };
            if top.name != pokemon {
                continue;
            }
            if let Some(position) = position(top) {
                out.push(Candidate {
                    at: s.clone(),
                    prefix: Vec::new(),
                    x: pk.stack[0],
                    position,
                });
            }
        }
        let mut seen: Vec<&str> = Vec::new();
        for &id in &me.hand {
            let (Some(card), Some(print)) = (s.card(id), s.state().print_of(id)) else {
                continue;
            };
            if !card.is_basic_pokemon() || card.name != pokemon || seen.contains(&print) {
                continue;
            }
            let Some(position) = position(card) else {
                continue;
            };
            seen.push(print);
            let mut at = s.clone();
            let mut prefix = Vec::new();
            let ctx = Ctx {
                x: id,
                position,
                ..Ctx::default()
            };
            if self.run(&mut at, &mut prefix, Command::PlayBasic { card: id }, &ctx)? != Ran::Done {
                continue;
            }
            out.push(Candidate {
                at,
                prefix,
                x: id,
                position,
            });
        }
        Ok(out)
    }

    fn turn(&self, s: &Session) -> Turn {
        let state = s.state();
        let cards = self.search.cards;
        let supporter_played = supporter_played_this_turn(state, cards, self.player);
        let accelerates = self.decklist(s).iter().any(|print| {
            cards
                .of_print(print)
                .is_some_and(|card| (!card.is_supporter() || !supporter_played) && attaches(card).is_some())
        });
        Turn {
            attach_unused: !energy_attached_this_turn(state, self.player),
            retreated: retreated_this_turn(state, self.player),
            supporter_played,
            accelerates,
        }
    }

    fn pieces(&self, s: &Session, x: Id, position: u8, attack: &str) -> Pieces {
        let me = &s.state().players[self.player as usize];
        let active = me.active.as_ref().filter(|pk| pk.stack[0] == x);
        let stopped = active.is_some_and(|pk| {
            matches!(
                pk.conditions.rotation,
                Some(ConditionKind::Asleep | ConditionKind::Paralyzed)
            ) || s.lockouts(self.player).attack_locked(x, attack)
        });
        Pieces {
            active: active.is_some(),
            short: self.short(s, x, position, &[]),
            stopped,
        }
    }

    /// The units of Energy X is short of for the attack's cost, with `more` attached too.
    fn short(&self, s: &Session, x: Id, position: u8, more: &[&Card]) -> u32 {
        let Some(cost) = continuous::attack_cost_of(s, self.player, x, position) else {
            return u32::MAX;
        };
        let Some((holder, mut units)) = self.units_on(s, x) else {
            return u32::MAX;
        };
        units.extend(more.iter().flat_map(|card| cards::energy_provided(card, holder)));
        shortage(&units, &cost)
    }

    /// The top card of the player's Pokémon `bottom` and the units its attached Energy provides.
    fn units_on<'s>(&self, s: &'s Session, bottom: Id) -> Option<(&'s Card, Vec<Unit>)> {
        let me = &s.state().players[self.player as usize];
        let pk = me
            .active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack[0] == bottom)?;
        let holder = s.card(*pk.stack.last()?)?;
        let units = pk
            .attached
            .iter()
            .filter_map(|&id| s.card(id))
            .flat_map(|card| cards::energy_provided(card, holder))
            .collect();
        Some((holder, units))
    }

    /// The prints with a copy where the player could still use it this turn: the deck as they
    /// know it, and the hand.
    fn available(&self, s: &Session) -> Vec<(Print, OutPlace)> {
        let state = s.state();
        let me = &state.players[self.player as usize];
        let mut out: Vec<(Print, OutPlace)> = Vec::new();
        let mut add = |print: &str, place: OutPlace| {
            if !out.iter().any(|(p, at)| p == print && *at == place) {
                out.push((print.to_string(), place));
            }
        };
        for (print, n) in known_deck(s, self.player) {
            if n > 0 {
                add(&print, OutPlace::Deck);
            }
        }
        for &id in me.deck.top.iter().chain(&me.deck.bottom) {
            if let Some(print) = state.print_of(id) {
                add(print, OutPlace::Deck);
            }
        }
        for &id in &me.hand {
            if let Some(print) = state.print_of(id) {
                add(print, OutPlace::Hand);
            }
        }
        out
    }

    /// The candidate's ways left, after pruning, and their outs.
    fn ways(&self, s: &Session, c: &Candidate, pieces: &Pieces, turn: &Turn) -> Ways {
        let cards = self.search.cards;
        let available = self.available(s);
        let card_of = |print: &str| cards.of_print(print);
        let in_deck = |print: &str| {
            available
                .iter()
                .any(|(p, at)| p == print && *at == OutPlace::Deck)
        };
        let x_top = self.units_on(s, c.x).map(|(holder, _)| holder);

        // Energy: what one manual attachment can fill, and whether acceleration can.
        let fills = |card: &Card| {
            pieces
                .short
                .saturating_sub(self.short(s, c.x, c.position, &[card]))
        };
        let energy: Vec<&(Print, OutPlace)> = available
            .iter()
            .filter(|(p, _)| card_of(p).is_some_and(|card| card.kind == Kind::Energy))
            .collect();
        let manual_most = if turn.attach_unused {
            energy
                .iter()
                .filter_map(|(p, _)| card_of(p))
                .map(fills)
                .max()
                .unwrap_or(0)
        } else {
            0
        };
        let energy_needs_attach = pieces.short > 0 && !turn.accelerates;
        let energy_dead = pieces.short > manual_most && !turn.accelerates;

        // Active: the retreat, paid with Energy X doesn't need, or a switching card.
        let me = &s.state().players[self.player as usize];
        let retreat_alive = !pieces.active && !turn.retreated && {
            let active = me.active.as_ref().map(|pk| pk.stack[0]);
            let on_active = active.and_then(|a| self.units_on(s, a));
            let need = continuous::retreat_cost(s, self.player)
                .saturating_sub(on_active.as_ref().map_or(0, |(_, u)| u.len() as u32));
            let one_card = on_active.as_ref().map_or(0, |(holder, _)| {
                energy
                    .iter()
                    .filter_map(|(p, _)| card_of(p))
                    .map(|card| cards::energy_provided(card, holder).len() as u32)
                    .max()
                    .unwrap_or(0)
            });
            need == 0 || turn.accelerates || (turn.attach_unused && !energy_needs_attach && need <= one_card)
        };
        let usable = |card: &Card| !card.is_supporter() || !turn.supporter_played;
        let switches: Vec<&(Print, OutPlace)> = available
            .iter()
            .filter(|(p, _)| card_of(p).is_some_and(|card| usable(card) && switching(card)))
            .collect();
        let active_dead = !pieces.active && !retreat_alive && switches.is_empty();

        let no_way = if active_dead {
            Some(Piece::Active)
        } else if energy_dead {
            Some(Piece::Energy { units: pieces.short })
        } else {
            None
        };
        let mut outs = Vec::new();
        if no_way.is_some() {
            return Ways {
                no_way,
                outs,
                retreat: false,
            };
        }
        let mut out = |print: &str, place: OutPlace, kind: OutKind| {
            let Some(card) = card_of(print) else {
                return;
            };
            if !outs.iter().any(|o: &Out| o.print == print && o.place == place) {
                outs.push(Out {
                    print: print.to_string(),
                    kind,
                    supported: matches!(cards::status(card), Status::Supported(_)),
                    place,
                    ability: None,
                });
            }
        };
        // A search for one of `wanted` (prints with a copy in the deck).
        let searches_for = |wanted: &[&Card]| -> Vec<&(Print, OutPlace)> {
            available
                .iter()
                .filter(|(p, _)| {
                    card_of(p).is_some_and(|card| {
                        usable(card)
                            && deck_searches(card)
                                .iter()
                                .any(|f| wanted.iter().any(|w| f.passes(w)))
                    })
                })
                .collect()
        };
        if !pieces.active {
            for (p, place) in &switches {
                out(p, *place, OutKind::Named);
            }
            let in_the_deck: Vec<&Card> = switches
                .iter()
                .filter(|(p, _)| in_deck(p))
                .filter_map(|(p, _)| card_of(p))
                .collect();
            for (p, place) in searches_for(&in_the_deck) {
                out(p, *place, OutKind::Search);
            }
        }
        if pieces.short > 0 {
            if turn.attach_unused {
                let filling: Vec<&(Print, OutPlace)> = energy
                    .iter()
                    .copied()
                    .filter(|(p, _)| card_of(p).is_some_and(|card| fills(card) > 0))
                    .collect();
                for (p, place) in &filling {
                    out(p, *place, OutKind::Named);
                }
                let in_the_deck: Vec<&Card> = filling
                    .iter()
                    .filter(|(_, place)| *place == OutPlace::Deck)
                    .filter_map(|(p, _)| card_of(p))
                    .collect();
                for (p, place) in searches_for(&in_the_deck) {
                    out(p, *place, OutKind::Search);
                }
            }
            if turn.accelerates {
                for (p, place) in &available {
                    let fits = card_of(p).is_some_and(|card| {
                        usable(card)
                            && attaches(card).is_some_and(|onto| x_top.is_some_and(|x| onto.passes(x)))
                    });
                    if fits {
                        out(p, *place, OutKind::Named);
                    }
                }
            }
        }
        Ways {
            no_way: None,
            outs,
            retreat: retreat_alive,
        }
    }

    /// The candidate's plans, in groups the line tree shows as one option each (one per way of
    /// the manual attachment: each Energy card that fills a short unit, by units and trigger),
    /// each group in the order its plans are preferred.
    fn plans(&self, s: &Session, c: &Candidate, pieces: &Pieces, ways: &Ways) -> Vec<Vec<Plan>> {
        let state = s.state();
        let legal: Vec<Command> = s
            .legal_commands()
            .into_iter()
            .filter(|(_, verdict)| verdict.is_ok())
            .map(|(command, _)| command)
            .collect();
        let deck: Vec<Print> = known_deck(s, self.player)
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(p, _)| p)
            .collect();
        let card_of = |id: Id| s.card(id);
        let print_of = |id: Id| state.print_of(id).unwrap_or_default().to_string();
        let mut switch_cmds: Vec<(Print, Command)> = Vec::new();
        let mut search_cmds: Vec<(Print, Command, Vec<&'static Filter>)> = Vec::new();
        let mut accel = false;
        for command in &legal {
            let card = match command {
                Command::PlayCard { card } | Command::PlayBasic { card } => *card,
                Command::UseAbility { pokemon } => self.top_of(s, *pokemon).unwrap_or(*pokemon),
                _ => continue,
            };
            let Some(data) = card_of(card) else { continue };
            let print = print_of(card);
            if matches!(command, Command::PlayCard { .. })
                && switching(data)
                && !switch_cmds.iter().any(|(p, _)| *p == print)
            {
                switch_cmds.push((print.clone(), command.clone()));
            }
            let filters = deck_searches(data);
            if !filters.is_empty() && !search_cmds.iter().any(|(p, _, _)| *p == print) {
                search_cmds.push((print.clone(), command.clone(), filters));
            }
            accel |= !matches!(command, Command::PlayBasic { .. }) && attaches(data).is_some();
        }
        // The Energy cards in the hand that fill a short unit on X, one per units and trigger.
        let me = &state.players[self.player as usize];
        let x_top = self.units_on(s, c.x).map(|(holder, _)| holder);
        let mut classes: Vec<(Vec<Unit>, Option<Print>, Id)> = Vec::new();
        let mut spare_energy: Vec<Id> = Vec::new();
        for &id in &me.hand {
            let (Some(card), Some(x)) = (card_of(id), x_top) else {
                continue;
            };
            if card.kind != Kind::Energy {
                continue;
            }
            let trigger = cards::attach_script(card).map(|_| print_of(id));
            if trigger.is_none() && !spare_energy.iter().any(|&e| print_of(e) == print_of(id)) {
                spare_energy.push(id);
            }
            if self.short(s, c.x, c.position, &[card]) >= pieces.short {
                continue;
            }
            let units = cards::energy_provided(card, x);
            if !classes.iter().any(|(u, t, _)| *u == units && *t == trigger) {
                classes.push((units, trigger, id));
            }
        }
        let finds = |filters: &[&Filter], print: &str| {
            self.search
                .cards
                .of_print(print)
                .is_some_and(|card| filters.iter().any(|f| f.passes(card)))
        };

        let mut active_ways = Vec::new();
        if pieces.active {
            active_ways.push(ActiveWay::Already);
        } else {
            if ways.retreat {
                active_ways.push(ActiveWay::Retreat(None));
            }
            for (_, command) in &switch_cmds {
                active_ways.push(ActiveWay::Switch(command.clone()));
            }
            for (_, command, filters) in &search_cmds {
                for print in &deck {
                    let switches = self.search.cards.of_print(print).is_some_and(switching);
                    if switches && finds(filters, print) {
                        active_ways.push(ActiveWay::SearchSwitch(command.clone(), print.clone()));
                    }
                }
            }
            if ways.retreat && !energy_attached_this_turn(state, self.player) {
                for &e in &spare_energy {
                    active_ways.push(ActiveWay::Retreat(Some(e)));
                }
            }
        }
        let mut energy_ways: Vec<EnergyWay> = Vec::new();
        if pieces.short == 0 {
            energy_ways.push(EnergyWay::Nothing);
        } else {
            if accel {
                energy_ways.push(EnergyWay::Nothing);
            }
            for (_, _, id) in &classes {
                energy_ways.push(EnergyWay::Attach(*id));
            }
            if !energy_attached_this_turn(state, self.player) {
                for (_, command, filters) in &search_cmds {
                    for print in &deck {
                        let fills = self.search.cards.of_print(print).is_some_and(|card| {
                            card.kind == Kind::Energy
                                && self.short(s, c.x, c.position, &[card]) < pieces.short
                        });
                        if fills && finds(filters, print) {
                            energy_ways.push(EnergyWay::SearchAttach(command.clone(), print.clone()));
                        }
                    }
                }
            }
        }
        let accelerate: &[bool] = if accel && pieces.short > 0 {
            &[false, true]
        } else {
            &[false]
        };
        let mut groups = Vec::new();
        for energy in &energy_ways {
            let mut group = Vec::new();
            for active in &active_ways {
                let attaches_twice =
                    matches!(active, ActiveWay::Retreat(Some(_))) && !matches!(energy, EnergyWay::Nothing);
                if attaches_twice {
                    continue;
                }
                for &accelerate in accelerate {
                    group.push(Plan {
                        active: active.clone(),
                        energy: energy.clone(),
                        accelerate,
                    });
                }
            }
            if !group.is_empty() {
                groups.push(group);
            }
        }
        groups
    }

    /// The top card of the player's Pokémon `bottom`.
    fn top_of(&self, s: &Session, bottom: Id) -> Option<Id> {
        let me = &s.state().players[self.player as usize];
        me.active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack[0] == bottom)
            .and_then(|pk| pk.stack.last().copied())
    }

    /// The plan played from the candidate's session, up to the goal's check; none when the
    /// engine doesn't allow one of its commands (the plan doesn't apply here).
    fn plan_line(&self, c: &Candidate<'c>, plan: &Plan) -> Result<Option<LineStep>, SolveError> {
        match self.try_plan(c, plan) {
            Err(SolveError::Refused { card, step, reason }) => {
                let skip = Skip { card, step, reason };
                let mut skipped = self.skipped.borrow_mut();
                if !skipped.contains(&skip) {
                    skipped.push(skip);
                }
                Ok(None)
            }
            other => other,
        }
    }

    fn try_plan(&self, c: &Candidate<'c>, plan: &Plan) -> Result<Option<LineStep>, SolveError> {
        let mut s = c.at.clone();
        let mut steps = c.prefix.clone();
        let mut keep = Vec::new();
        if let ActiveWay::Switch(Command::PlayCard { card }) | ActiveWay::Retreat(Some(card)) = &plan.active {
            keep.push(*card);
        }
        if let EnergyWay::Attach(card) = &plan.energy {
            keep.push(*card);
        }
        let ctx = Ctx {
            x: c.x,
            position: c.position,
            keep,
            ..Ctx::default()
        };
        // Done, and back at the player's commands (no draw before the last step).
        let go = |s: &mut Session<'c>, steps: &mut Vec<Played>, command: Command, ctx: &Ctx| {
            self.run(s, steps, command, ctx)
                .map(|ran| ran == Ran::Done && matches!(s.pause(), Pause::Commands(_)))
        };
        // Searches first.
        let mut searches = Vec::new();
        if let ActiveWay::SearchSwitch(command, print) = &plan.active {
            searches.push((command, print));
        }
        if let EnergyWay::SearchAttach(command, print) = &plan.energy {
            searches.push((command, print));
        }
        for (command, print) in searches {
            let ctx = Ctx {
                find: Some(print.clone()),
                ..ctx.clone()
            };
            if !go(&mut s, &mut steps, command.clone(), &ctx)? {
                return Ok(None);
            }
        }
        // Accelerations onto X on the Bench.
        if plan.accelerate {
            let mut tried: Vec<Id> = Vec::new();
            while self.short(&s, c.x, c.position, &[]) > 0 {
                let next = s.legal_commands().into_iter().find_map(|(command, verdict)| {
                    let card = match &command {
                        Command::PlayCard { card } => *card,
                        Command::UseAbility { pokemon } => *pokemon,
                        _ => return None,
                    };
                    let data = match &command {
                        Command::UseAbility { pokemon } => s.card(self.top_of(&s, *pokemon)?)?,
                        _ => s.card(card)?,
                    };
                    (verdict.is_ok()
                        && !tried.contains(&card)
                        && !ctx.keep.contains(&card)
                        && attaches(data).is_some())
                    .then_some((card, command))
                });
                let Some((card, command)) = next else { break };
                tried.push(card);
                if !go(&mut s, &mut steps, command, &ctx)? {
                    return Ok(None);
                }
            }
        }
        // X into the Active Spot.
        match &plan.active {
            ActiveWay::Already => {}
            ActiveWay::Retreat(attach) => {
                if let Some(card) = attach {
                    let Some(onto) = s.state().players[self.player as usize]
                        .active
                        .as_ref()
                        .map(|pk| pk.stack[0])
                    else {
                        return Ok(None);
                    };
                    if !go(
                        &mut s,
                        &mut steps,
                        Command::AttachEnergy { card: *card, onto },
                        &ctx,
                    )? {
                        return Ok(None);
                    }
                }
                if !go(&mut s, &mut steps, Command::Retreat { to: c.x }, &ctx)? {
                    return Ok(None);
                }
            }
            ActiveWay::Switch(command) => {
                if !go(&mut s, &mut steps, command.clone(), &ctx)? {
                    return Ok(None);
                }
            }
            ActiveWay::SearchSwitch(_, print) => {
                let Some(card) = self.in_hand(&s, print) else {
                    return Ok(None);
                };
                if !go(&mut s, &mut steps, Command::PlayCard { card }, &ctx)? {
                    return Ok(None);
                }
            }
        }
        // The manual attachment onto X, last: its trigger's draw comes after everything else.
        let card = match &plan.energy {
            EnergyWay::Nothing => None,
            EnergyWay::Attach(card) => Some(*card),
            EnergyWay::SearchAttach(_, print) => match self.in_hand(&s, print) {
                Some(card) => Some(card),
                None => return Ok(None),
            },
        };
        if let Some(card) = card
            && self.run(
                &mut s,
                &mut steps,
                Command::AttachEnergy { card, onto: c.x },
                &ctx,
            )? != Ran::Done
        {
            return Ok(None);
        }
        let end = match s.pause().clone() {
            Pause::Chance(chance) => self.draw_end(&s, &chance)?,
            _ => LineStep::End {
                reached: self.search.holds(&s),
            },
        };
        Ok(Some(chain(steps, end)))
    }

    /// A copy of the print in the player's hand.
    fn in_hand(&self, s: &Session, print: &str) -> Option<Id> {
        let state = s.state();
        state.players[self.player as usize]
            .hand
            .iter()
            .copied()
            .find(|&id| state.print_of(id) == Some(print))
    }

    /// An attach trigger's draw at the end of a plan. The goal reads only the Active, its
    /// attached cards and what stops it, and a draw only moves cards from the deck to the
    /// hand: every outcome gives the same answer, so the draw is one step with the chance 1.
    fn draw_end(&self, s: &Session, chance: &crate::engine::Chance) -> Result<LineStep, SolveError> {
        let ChanceKind::Cards { count, .. } = chance.kind else {
            return Ok(LineStep::End { reached: false });
        };
        let example: Vec<Print> = chance
            .pool
            .iter()
            .flat_map(|(p, n)| std::iter::repeat_n(p.clone(), *n as usize))
            .take(count as usize)
            .collect();
        let mut after = s.clone();
        let reached = after.call(Outcome::Cards(example)).is_ok() && self.search.holds(&after);
        let odds = if reached { 1.0 } else { 0.0 };
        Ok(LineStep::Chance {
            odds,
            kind: ChanceStep::Draw,
            outcomes: Vec::new(),
            others: Some(Others {
                count: hands(&chance.pool, count),
                chance: 1.0,
                odds,
            }),
            no_way: None,
            report: Annex::default(),
        })
    }

    /// Plays the command and answers the choices it asks. `Ran::NotAllowed` when the engine
    /// doesn't allow the command (it writes nothing).
    fn run(
        &self,
        s: &mut Session<'c>,
        steps: &mut Vec<Played>,
        command: Command,
        ctx: &Ctx,
    ) -> Result<Ran, SolveError> {
        let count = self.positions.get() + 1;
        self.positions.set(count);
        if count > self.search.max_positions {
            return Err(SolveError::TooBig);
        }
        let playing = match command {
            Command::PlayCard { card } | Command::PlayBasic { card } | Command::AttachEnergy { card, .. } => {
                Some(card)
            }
            Command::UseAbility { pokemon } => Some(pokemon),
            Command::Retreat { to } => Some(to),
            _ => None,
        };
        let name = playing
            .and_then(|id| s.card(id))
            .map_or_else(String::new, |card| card.name.clone());
        let written = s.record().nodes.len();
        if s.submit(command.clone()).is_err() {
            return Ok(Ran::NotAllowed);
        }
        steps.push((Step::Command(command), s.record().nodes[written..].to_vec()));
        let ctx = Ctx {
            playing,
            ..ctx.clone()
        };
        loop {
            match s.pause().clone() {
                Pause::Choice(choice) if choice.player == self.player => {
                    let picks = self.pick(s, &choice, &ctx);
                    let step = Step::Choice(picks);
                    let nodes = play_step(s, &step, &name)?;
                    steps.push((step, nodes));
                }
                Pause::Commands(p) if p == self.player => return Ok(Ran::Done),
                Pause::Chance(_) => return Ok(Ran::Done),
                _ => return Ok(Ran::NotAllowed),
            }
        }
    }

    /// The plan's answer to a choice: the search's card, X wherever a Pokémon is asked, the
    /// switching mode, an Energy that fills a short unit on X, discards the plan doesn't need;
    /// else the first allowed answer (a search "up to" takes nothing).
    fn pick(&self, s: &Session, choice: &Choice, ctx: &Ctx) -> Vec<Pick> {
        let min = choice.min as usize;
        let first = || match choice.only.first() {
            Some(only) => only.clone(),
            None => choice.options.iter().take(min).cloned().collect(),
        };
        let state = s.state();
        let want = match choice.kind {
            ChoiceKind::May if ctx.find.is_some() => choice.options.first().cloned(),
            ChoiceKind::Search => ctx
                .find
                .as_ref()
                .and_then(|find| {
                    choice.options.iter().find(|o| match o {
                        Pick::Print(p) => p == find,
                        Pick::Card(id) => state.print_of(*id) == Some(find.as_str()),
                        _ => false,
                    })
                })
                .or_else(|| {
                    // An attach's Energy from the discard pile.
                    choice.options.iter().find(|o| match o {
                        Pick::Card(id) => s.card(*id).is_some_and(|card| {
                            card.kind == Kind::Energy
                                && self.short(s, ctx.x, ctx.position, &[card])
                                    < self.short(s, ctx.x, ctx.position, &[])
                        }),
                        _ => false,
                    })
                })
                .cloned(),
            ChoiceKind::Benched | ChoiceKind::InPlay | ChoiceKind::Promote => {
                choice.options.iter().find(|o| **o == Pick::Card(ctx.x)).cloned()
            }
            ChoiceKind::Mode => self.switch_mode(s, choice, ctx),
            ChoiceKind::Discard => {
                return choice
                    .options
                    .iter()
                    .filter(|o| !matches!(o, Pick::Card(id) if ctx.keep.contains(id)))
                    .take(min)
                    .cloned()
                    .collect();
            }
            _ => None,
        };
        match want {
            Some(pick)
                if choice.max >= 1
                    && (choice.only.is_empty() || choice.only.contains(&vec![pick.clone()])) =>
            {
                vec![pick]
            }
            _ => first(),
        }
    }

    /// A "Choose 1" card's mode that switches the player's Active (by its effect, never the
    /// first offered: Kieran's switch is picked because it is one).
    fn switch_mode(&self, s: &Session, choice: &Choice, ctx: &Ctx) -> Option<Pick> {
        let card = s.card(ctx.playing?)?;
        let script = cards::of(&card.id)?.effect.script()?;
        let modes = script.steps.iter().find_map(|e| match e {
            Effect::Modes(modes) => Some(modes),
            _ => None,
        })?;
        let i = modes
            .iter()
            .position(|mode| mode.iter().any(|e| e.walk().any(|f| f.switches_your_active)))?;
        choice
            .options
            .iter()
            .find(|o| **o == Pick::Count(i as u32))
            .cloned()
    }
}

/// A candidate's ways left, after pruning.
struct Ways {
    /// A piece with no way left: the candidate can't reach the goal this turn.
    no_way: Option<Piece>,
    outs: Vec<Out>,
    /// The retreat way is left.
    retreat: bool,
}

/// How a command of a plan went.
#[derive(PartialEq, Eq)]
enum Ran {
    Done,
    NotAllowed,
}

/// The scripts a card's effects run when played or used this turn: a Trainer's, an Energy's
/// attach trigger, a Pokémon's Ability (not its attacks: attacking ends the turn).
fn turn_scripts(card: &Card) -> Vec<&'static Script> {
    match cards::of(&card.id).map(|def| &def.effect) {
        Some(CardEffect::Item(script) | CardEffect::Supporter(script)) => vec![script],
        Some(CardEffect::Energy(e)) => e.on_attach.iter().map(|t| &t.script).collect(),
        Some(CardEffect::Pokemon(p)) => p.ability.iter().map(|a| &a.script).collect(),
        _ => Vec::new(),
    }
}

/// Whether the card is a Trainer whose effect switches the player's Active (`switch_active`,
/// in any mode of a "Choose 1").
fn switching(card: &Card) -> bool {
    card.kind == Kind::Trainer
        && turn_scripts(card)
            .into_iter()
            .any(|script| facts::of_script(script).any(|f| f.switches_your_active))
}

/// The filters of the card's searches of the deck into the hand (a Trainer's, an Ability's).
fn deck_searches(card: &Card) -> Vec<&'static Filter> {
    if card.kind == Kind::Energy {
        return Vec::new();
    }
    turn_scripts(card)
        .into_iter()
        .flat_map(facts::of_script)
        .filter_map(|f| f.search)
        .filter(|search| search.from == Zone::Deck && search.to == Zone::Hand)
        .map(|search| search.filter)
        .collect()
}

/// The filter of the Pokémon an effect of the card attaches Energy onto (`attach`, a Trainer's
/// or an Ability's), if it has one.
fn attaches(card: &Card) -> Option<&'static Filter> {
    if card.kind == Kind::Energy {
        return None;
    }
    turn_scripts(card)
        .into_iter()
        .flat_map(facts::of_script)
        .find(|f| f.attach.is_some())
        .and_then(|f| f.reads_in_play)
}

/// The units a cost is short of from these units: its symbols less the most the units can pay
/// at once (typed symbols each by a unit of the type, {C} by any unit left).
fn shortage(units: &[Unit], cost: &[String]) -> u32 {
    let colorless = Type::Colorless.name();
    let typed: Vec<&str> = cost
        .iter()
        .map(String::as_str)
        .filter(|s| *s != colorless)
        .collect();
    fn augment(
        i: usize,
        typed: &[&str],
        units: &[Unit],
        seen: &mut [bool],
        owner: &mut [Option<usize>],
    ) -> bool {
        for u in 0..units.len() {
            if seen[u] || !units[u].counts_for(typed[i]) {
                continue;
            }
            seen[u] = true;
            if owner[u].is_none_or(|j| augment(j, typed, units, seen, owner)) {
                owner[u] = Some(i);
                return true;
            }
        }
        false
    }
    let mut owner = vec![None; units.len()];
    let matched = (0..typed.len())
        .filter(|&i| augment(i, &typed, units, &mut vec![false; units.len()], &mut owner))
        .count();
    let left = units.len() - matched;
    let colorless_paid = (cost.len() - typed.len()).min(left);
    (cost.len() - matched - colorless_paid) as u32
}

/// How many different hands of `count` cards the pool can give.
fn hands(pool: &crate::game::record::Contents, count: u32) -> u32 {
    let mut ways = vec![0u64; count as usize + 1];
    ways[0] = 1;
    for (_, n) in pool {
        let mut next = vec![0u64; count as usize + 1];
        for (have, w) in ways.iter().enumerate() {
            for take in 0..=(*n as usize).min(count as usize - have) {
                next[have + take] += w;
            }
        }
        ways = next;
    }
    ways[count as usize].min(u32::MAX as u64) as u32
}

/// An option's play and card, from the first step of its line: what the picker names.
fn first_play(s: &Session, line: &LineStep) -> (OptionPlay, Print) {
    let state = s.state();
    let print = |id: Id| state.print_of(id).unwrap_or_default().to_string();
    let top = |bottom: Id| {
        state
            .players
            .iter()
            .flat_map(|p| p.active.iter().chain(&p.bench))
            .find(|pk| pk.stack[0] == bottom)
            .and_then(|pk| pk.stack.last().copied())
            .unwrap_or(bottom)
    };
    match line {
        LineStep::Command { command, .. } => match command {
            Command::PlayBasic { card } => (OptionPlay::Bench, print(*card)),
            Command::AttachEnergy { card, .. } => (OptionPlay::Attach, print(*card)),
            Command::UseAbility { pokemon } => (OptionPlay::UseAbility, print(top(*pokemon))),
            Command::Retreat { to } => (OptionPlay::Retreat, print(top(*to))),
            Command::PlayCard { card } | Command::Evolve { card, .. } => (OptionPlay::Play, print(*card)),
            _ => (OptionPlay::Play, Print::new()),
        },
        LineStep::Options { options, .. } => (options[0].play, options[0].print.clone()),
        _ => (OptionPlay::Play, Print::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn units(types: &[&[Type]]) -> Vec<Unit> {
        types.iter().map(|t| Unit(t.to_vec())).collect()
    }

    fn cost(symbols: &[&str]) -> Vec<String> {
        symbols.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_shortage_counts_typed_symbols_first_then_colorless_from_the_units_left() {
        let f = Type::Fighting;
        let c = Type::Colorless;
        assert_eq!(shortage(&[], &cost(&["Fighting", "Fighting"])), 2);
        assert_eq!(shortage(&units(&[&[f]]), &cost(&["Fighting", "Fighting"])), 1);
        // A Colorless unit pays only {C}.
        assert_eq!(shortage(&units(&[&[c]]), &cost(&["Fighting", "Colorless"])), 1);
        assert_eq!(shortage(&units(&[&[f]]), &cost(&["Fighting", "Colorless"])), 1);
        assert_eq!(
            shortage(&units(&[&[f], &[c]]), &cost(&["Fighting", "Colorless"])),
            0
        );
        assert_eq!(shortage(&units(&[&[c], &[c]]), &cost(&["Fighting"])), 1);
    }

    #[test]
    fn hands_counts_the_different_draws_from_a_pool() {
        let pool = vec![("A".to_string(), 2), ("B".to_string(), 1)];
        // AA, AB.
        assert_eq!(hands(&pool, 2), 2);
        assert_eq!(hands(&pool, 3), 1);
        assert_eq!(hands(&pool, 1), 2);
    }
}
