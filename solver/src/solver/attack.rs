//! The pieces line rules with no draw (tickets M6b 08 and 09, `docs/solver.md`, "Can attack
//! goal (M6b)"). A Can attack or In play goal turns into missing pieces (the Pokémon X in
//! play, in the Active Spot, the Energy it is short of for the attack), each with ways read
//! from the card files by DSL word (the effect facts, `facts.rs`), never by card name. A way a
//! fact of the turn rules out is pruned: it makes no plan and no out. The In play piece's ways
//! make the candidates for X (in play already, a Basic benched, an evolution, Rare Candy, each
//! after a search when its card is in the deck); then a plan picks one way per other piece
//! within the turn's shared limits (the one manual attachment, the one retreat, the
//! Supporter), and the engine plays and checks it: searches first, then accelerations onto X
//! on the Bench, then X into the Active Spot, then the manual attachment onto X last, so an
//! attach trigger's draw comes after everything else.
//!
//! In play goals are answered by the one loop since M6b 16 (`rules/board.rs`): for them these
//! rules give only the outs and the piece with no way (`outs_and_no_way`), the draw groups'
//! classes (`tracked`) and the thin before a shuffle (`thinning_play`).
//!
//! Scope: Can attack and In play (of 1 Pokémon card or group) parts, alone, in an `or`, or in
//! an `and` with In hand parts already met (their cards kept); the prizes known for searches
//! (after the player's first deck search). Draws (M6b 10): each shuffle-and-draw Supporter and
//! drawing Ability is an option beside the plans, its draw split into groups by the cards of
//! the ways left (`Rules::tracked`). A candidate whose piece has no way left gives 0% at once, and when every
//! candidate has one the answer names it. Turning effects off (M6b 11): a play that turns off
//! what blocks a piece or an out (a Stadium, Tool Scrapper, X switched out, the attachment
//! that cures X) makes the candidate again from after it; a stopped candidate (Asleep,
//! Paralyzed, a lockout on the attack) makes no plan of its own, and a 0% answer with one
//! that nothing clears is not answered yet rather than a claim of no way.

use std::cell::{Cell, RefCell};

use crate::card_data::{Card, Kind};
use crate::cards::{self, CardEffect, Script, Status, Unit};
use crate::engine::continuous;
use crate::engine::{
    Chance, ChanceKind, Choice, ChoiceKind, Command, Effect, Filter, Outcome, Pause, Pick, Reason, Session,
    Type, skips_stage_1,
};
use crate::game::action::{ConditionKind, Zone};
use crate::game::queries::{energy_attached_this_turn, retreated_this_turn, supporter_played_this_turn};
use crate::game::{Id, Player, Print};

use super::facts;
use super::inert::{harmless_script, supporter_spent_or_playing};
use super::line::ChanceBranch;
use super::line::{ChanceStep, LineStep, NoWay, OptionPlay, Others, Piece, Skip};
use super::outs::{Out, OutKind, OutPlace, Outs};
use super::reach::scripts_of;
use super::report::Annex;
use super::rules::{Played, Step, chain, known_deck, one_or_options, plain_draw, play_step};
use super::sure_outs::{Draw, PiecesTracked};
use super::thin::draw_range;
use super::{CardGroup, Goal, Place, Search, SolveError};

/// Whether these rules answer the goal: a part of pieces (Can attack, In play of 1), an `or`
/// of them, or an `and` of one of those with In hand parts.
pub(super) fn covers(goal: &Goal) -> bool {
    match goal {
        Goal::And { parts } => {
            parts.iter().filter(|p| of_pieces(p)).count() == 1
                && parts
                    .iter()
                    .all(|p| of_pieces(p) || matches!(p, Goal::InHand { .. }))
        }
        goal => of_pieces(goal),
    }
}

/// A goal the pieces answer: a Can attack part, an In play part of 1, or an `or` of them.
fn of_pieces(goal: &Goal) -> bool {
    match goal {
        Goal::CanAttack { .. } | Goal::InPlay { at_least: 1, .. } => true,
        Goal::Or { parts } => !parts.is_empty() && parts.iter().all(of_pieces),
        _ => false,
    }
}

/// What a part of pieces wants of the Pokémon X.
#[derive(Clone, Copy)]
enum Want<'g> {
    /// X Active, its attack `attack` paid and nothing stopping it (pieces a to d).
    Attack { pokemon: &'g str, attack: &'g str },
    /// X in play at the place (pieces a, and b for the Active Spot).
    InPlay { group: &'g CardGroup, place: Place },
}

impl Want<'_> {
    /// Whether the card (of this print) can be X, and its attack's position (an In play part:
    /// 0).
    fn fits(&self, card: &Card, print: &str) -> Option<u8> {
        match self {
            Want::Attack { pokemon, attack } if card.name == *pokemon => card
                .attacks
                .iter()
                .position(|a| a.name == *attack)
                .map(|i| i as u8),
            Want::Attack { .. } => None,
            Want::InPlay { group, .. } => (card.kind == Kind::Pokemon
                && (group.prints.iter().any(|p| p == print) || group.names.contains(&card.name)))
            .then_some(0),
        }
    }

    fn place(&self) -> Place {
        match self {
            Want::Attack { .. } => Place::Active,
            Want::InPlay { place, .. } => *place,
        }
    }

    fn attack(&self) -> Option<&str> {
        match self {
            Want::Attack { attack, .. } => Some(attack),
            Want::InPlay { .. } => None,
        }
    }
}

/// The goal's alternatives: each part of pieces.
fn alternatives(goal: &Goal) -> Vec<Want<'_>> {
    match goal {
        Goal::CanAttack { pokemon, attack } => vec![Want::Attack { pokemon, attack }],
        Goal::InPlay { cards, place, .. } => vec![Want::InPlay {
            group: cards,
            place: *place,
        }],
        Goal::Or { parts } => parts.iter().flat_map(alternatives).collect(),
        Goal::And { parts } => parts
            .iter()
            .filter(|p| of_pieces(p))
            .flat_map(alternatives)
            .collect(),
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

/// Whether the goal's pieces are only In play pieces (and In hand parts in an `and`): the one
/// loop answers it (`rules.rs`, M6b 16), these rules only its outs and its piece with no way.
pub(super) fn in_play_only(goal: &Goal) -> bool {
    fn no_attack(goal: &Goal) -> bool {
        match goal {
            Goal::CanAttack { .. } => false,
            Goal::Or { parts } | Goal::And { parts } => parts.iter().all(no_attack),
            _ => true,
        }
    }
    covers(goal) && no_attack(goal)
}

/// The rules' answer from `s`, the goal not holding there.
pub(super) fn answer<'c>(search: &Search<'c>, s: &Session<'c>) -> Result<Answer, SolveError> {
    answer_with(search, s, true)
}

/// The In play pieces' outs and piece with no way from `s` (`in_play_only`): the answer with
/// no line built.
pub(super) fn outs_and_no_way<'c>(
    search: &Search<'c>,
    s: &Session<'c>,
) -> Result<(Outs, Option<Box<NoWay>>), SolveError> {
    let answer = answer_with(search, s, false)?;
    Ok((answer.outs, answer.no_way))
}

/// The cards the In play pieces' ways left read at `s`, for a draw's groups (`Rules::tracked`),
/// with no In hand cards kept.
pub(super) fn tracked(search: &Search, s: &Session) -> PiecesTracked {
    rules_for(search, Vec::new(), false).tracked(s)
}

/// The play before a shuffle that thins the deck (`Rules::thin`'s next play), none past it.
pub(super) fn thinning_play(search: &Search, s: &Session, supporter: Option<Id>) -> Option<Command> {
    let rules = rules_for(search, Vec::new(), false);
    if rules.reads_sizes(s) {
        return None;
    }
    rules.next_thin(s, supporter.unwrap_or(Id::MAX), &[])
}

fn rules_for<'r, 'c>(search: &'r Search<'c>, keep: Vec<Id>, lines: bool) -> Rules<'r, 'c> {
    Rules {
        search,
        player: search.player,
        keep,
        lines,
        skipped: RefCell::new(Vec::new()),
        positions: Cell::new(0),
        harmless: RefCell::new(Vec::new()),
    }
}

fn answer_with<'c>(search: &Search<'c>, s: &Session<'c>, lines: bool) -> Result<Answer, SolveError> {
    let player = search.player;
    if s.state().players[player as usize].deck.contents.is_none() {
        return Err(SolveError::NotAnsweredYet);
    }
    // An In play part counts Pokémon only (a Stadium is not answered yet).
    let cards = search.cards;
    let pokemon_only = |group: &CardGroup| {
        group
            .prints
            .iter()
            .all(|p| cards.of_print(p).is_some_and(|c| c.kind == Kind::Pokemon))
            && group
                .names
                .iter()
                .all(|n| cards.named(n).iter().all(|c| c.kind == Kind::Pokemon))
    };
    let wants = alternatives(search.goal);
    if wants
        .iter()
        .any(|w| matches!(w, Want::InPlay { group, .. } if !pokemon_only(group)))
    {
        return Err(SolveError::NotAnsweredYet);
    }
    // An `and`'s In hand parts: met already, as many of their cards as each counts kept (no
    // search for them yet).
    let mut keep = Vec::new();
    if let Goal::And { parts } = search.goal {
        let state = s.state();
        for part in parts {
            if let Goal::InHand {
                cards: group,
                at_least,
            } = part
            {
                if !search.holds_part(part, s) {
                    return Err(SolveError::NotAnsweredYet);
                }
                let kept: Vec<Id> = state.players[player as usize]
                    .hand
                    .iter()
                    .copied()
                    .filter(|id| search.in_group(group, state, *id) && !keep.contains(id))
                    .take(*at_least as usize)
                    .collect();
                keep.extend(kept);
            }
        }
    }
    let rules = rules_for(search, keep, lines);
    let mut best: Option<LineStep> = None;
    let mut outs: Vec<Out> = Vec::new();
    let mut no_way = None;
    let mut stopped = false;
    let mut any_way = false;
    for want in wants {
        let alt = rules.alternative(s, want)?;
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
    // The draws (M6b 10): each a line of its own beside the best with no draw.
    if lines && any_way && best.as_ref().is_none_or(|b| b.odds() < 1.0) {
        best = rules.with_draws(s, best)?;
    }
    let odds = best.as_ref().map_or(0.0, LineStep::odds);
    if odds == 0.0 && stopped {
        return Err(SolveError::NotAnsweredYet);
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
    /// The cards of an `and`'s In hand parts: never discarded.
    keep: Vec<Id>,
    /// Whether to build the lines; else only the outs and the pieces with no way.
    lines: bool,
    /// The plans dropped because the engine refused one of their choices (ADR 0007).
    skipped: RefCell<Vec<Skip>>,
    positions: Cell<u64>,
    /// The prints each draw the line is inside counted as harmless, outermost first: a later
    /// draw must count them together (`docs/solver.md`, "One model", "Exactness").
    harmless: RefCell<Vec<Vec<Print>>>,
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

/// A Pokémon that can be X, by a way of the In play piece: one in play, a Basic benched from
/// the hand (or found by a search first), a Pokémon in play evolved into X (X from the hand or
/// found by a search), a Basic in play evolved by Rare Candy.
struct Candidate<'c> {
    /// The session with X in play.
    at: Session<'c>,
    /// The steps that put it there, with their nodes.
    prefix: Vec<Played>,
    /// The print of the card the steps put into play as X; none when X was in play already.
    put: Option<Print>,
    /// Whether the steps play a search.
    searched: bool,
    /// Its bottom card.
    x: Id,
    /// The attack's position on its top card.
    position: u8,
    /// A play that turned something off made it (M6b 11): its pieces with no way left name
    /// none, since the candidate it came from is named.
    variant: bool,
    /// The card of that play, an out when the candidate has a line.
    off: Option<Print>,
    /// The plays that play allowed which the engine refused before it (an Ability once its
    /// holder left the Active Spot).
    unblocked: Vec<Command>,
}

/// The pieces of a candidate that may be missing.
struct Pieces {
    /// X is Active, or the part doesn't need it there.
    active: bool,
    /// The units of Energy it is short of for the attack's cost.
    short: u32,
    /// Something stops the attack (piece d, "nothing stops it"): Asleep or Paralyzed in the
    /// Active Spot, or a lockout on the attack.
    stopped: bool,
    /// Asleep or Paralyzed.
    condition: bool,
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
    /// The print an evolution choice takes (Rare Candy's Stage 2).
    evolve_to: Option<Print>,
    /// Cards the plan still needs: never discarded.
    keep: Vec<Id>,
    /// The Benched Pokémon a switch out of the Active Spot takes (else X).
    to: Option<Id>,
    /// A discard of Tools takes the opponent's (Tool Scrapper turning their Tool off).
    scrap: bool,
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

    fn alternative(&self, s: &Session<'c>, want: Want) -> Result<Alternative, SolveError> {
        let mut candidates = self.candidates(s, want)?;
        // The candidates after a play that turns off what blocks a piece or an out (M6b 11).
        let mut variants = Vec::new();
        let mut cleared: Vec<usize> = Vec::new();
        for (i, c) in candidates.iter().enumerate() {
            let more = self.off_variants(c, want)?;
            if more
                .iter()
                .any(|v| !self.pieces(&v.at, v.x, v.position, want).stopped)
            {
                cleared.push(i);
            }
            variants.extend(more);
        }
        let base = candidates.len();
        candidates.extend(variants);
        let mut alt = Alternative {
            line: None,
            outs: Vec::new(),
            no_way: None,
            stopped: false,
        };
        let name = self.pokemon_name(want);
        // The In play piece's outs, by the print each would put into play as X.
        let in_play_outs = self.in_play_outs(s, want);
        if candidates.is_empty() && in_play_outs.is_empty() {
            alt.no_way = Some(NoWay {
                pokemon: name,
                piece: Piece::InPlay,
            });
            return Ok(alt);
        }
        let mut alive: Vec<&Print> = Vec::new();
        let mut lines: Vec<(OptionPlay, Print, LineStep)> = Vec::new();
        for (i, c) in candidates.iter().enumerate() {
            let pieces = self.pieces(&c.at, c.x, c.position, want);
            if pieces.stopped {
                if i < base && !cleared.contains(&i) {
                    // Nothing in the hand clears it: a draw may still find a way's card.
                    alt.stopped = true;
                    if self.off_cards_in_deck(s) {
                        alt.line.get_or_insert(LineStep::End { reached: false });
                    }
                }
                continue;
            }
            let turn = self.turn(&c.at);
            let ways = self.ways(&c.at, c, &pieces, &turn);
            if let Some(piece) = ways.no_way.clone() {
                if c.variant || self.stadium_in_deck_may_help(s) {
                    // The candidate it came from is named, or has a way of its own; or a
                    // Stadium a draw may find would replace the one in play.
                    alt.line.get_or_insert(LineStep::End { reached: false });
                } else {
                    alt.no_way = alt.no_way.or(Some(NoWay {
                        pokemon: name.clone(),
                        piece,
                    }));
                }
                continue;
            }
            if let Some(put) = &c.put {
                alive.push(put);
            }
            for out in ways.outs.iter() {
                add_out(&mut alt.outs, out);
            }
            if let Some(off) = &c.off {
                add_out(
                    &mut alt.outs,
                    &new_out(self.search.cards, off, OutPlace::Hand, OutKind::Named),
                );
            }
            let plans = if self.lines {
                self.plans(&c.at, c, &pieces, &ways)
            } else {
                Vec::new()
            };
            for group in plans {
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
        // The In play piece's outs for each print no candidate puts into play (it needs a
        // draw first), or that a candidate with no dead piece puts into play.
        for (put, outs) in &in_play_outs {
            let built = candidates.iter().any(|c| c.put.as_ref() == Some(put));
            if !built || alive.contains(&put) {
                if !built {
                    alt.line.get_or_insert(LineStep::End { reached: false });
                }
                for out in outs {
                    add_out(&mut alt.outs, out);
                }
            }
        }
        if !lines.is_empty() {
            alt.line = Some(one_or_options(s, lines));
        }
        Ok(alt)
    }

    /// The Pokémon the part names, for the answer's piece with no way: a Can attack part's,
    /// an In play part's first card's.
    fn pokemon_name(&self, want: Want) -> String {
        match want {
            Want::Attack { pokemon, .. } => pokemon.to_string(),
            Want::InPlay { group, .. } => group
                .prints
                .iter()
                .find_map(|p| self.search.cards.of_print(p))
                .map(|c| c.name.clone())
                .or_else(|| group.names.first().cloned())
                .unwrap_or_default(),
        }
    }

    /// The searches the player can play now (a Trainer's, a bench trigger's, an Ability's),
    /// one per print, with the filters of their deck-to-hand searches.
    fn search_commands(&self, s: &Session) -> Vec<(Print, Command, Vec<&'static Filter>)> {
        let state = s.state();
        let mut out: Vec<(Print, Command, Vec<&'static Filter>)> = Vec::new();
        for (command, verdict) in s.legal_commands() {
            if verdict.is_err() {
                continue;
            }
            let card = match &command {
                Command::PlayCard { card } | Command::PlayBasic { card } => *card,
                Command::UseAbility { pokemon } => self.top_of(s, *pokemon).unwrap_or(*pokemon),
                _ => continue,
            };
            let Some(data) = s.card(card) else { continue };
            let print = state.print_of(card).unwrap_or_default().to_string();
            let filters = deck_searches(data);
            if !filters.is_empty() && !out.iter().any(|(p, _, _)| *p == print) {
                out.push((print, command, filters));
            }
        }
        out
    }

    /// Each Pokémon that can be X, by the In play piece's ways: the player's Pokémon in play
    /// that fit, then for each card that fits, in the hand or found by a search the player can
    /// play now (one per print and source): a Basic benched, each Pokémon in play that can
    /// evolve into it now, each Basic in play Rare Candy can evolve into it now (Rare Candy
    /// from the hand or found by a search). A way the engine doesn't allow makes no candidate.
    fn candidates(&self, s: &Session<'c>, want: Want) -> Result<Vec<Candidate<'c>>, SolveError> {
        let state = s.state();
        let cards = self.search.cards;
        let me = &state.players[self.player as usize];
        let place = want.place();
        let mut out = Vec::new();
        // Where X may be once in play: a Bench goal can't use the Active.
        let fits_place = |active: bool| !(place == Place::Bench && active);
        for (i, pk) in me.active.iter().chain(&me.bench).enumerate() {
            let Some(top) = pk.stack.last().and_then(|&id| s.card(id)) else {
                continue;
            };
            let print = state
                .print_of(*pk.stack.last().unwrap_or(&pk.stack[0]))
                .unwrap_or_default();
            let active = i == 0 && me.active.is_some();
            if let Some(position) = want.fits(top, print).filter(|_| fits_place(active)) {
                out.push(Candidate {
                    at: s.clone(),
                    prefix: Vec::new(),
                    put: None,
                    searched: false,
                    x: pk.stack[0],
                    position,
                    variant: false,
                    off: None,
                    unblocked: Vec::new(),
                });
            }
        }
        // The sources of a card: the hand, or a search found by its command.
        let searches = self.search_commands(s);
        let deck: Vec<Print> = known_deck(s, self.player)
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(p, _)| p)
            .collect();
        let sources = |fits: &dyn Fn(&Card, &str) -> bool| -> Vec<(Print, Option<Command>)> {
            let mut found: Vec<(Print, Option<Command>)> = Vec::new();
            for &id in &me.hand {
                let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                    continue;
                };
                if fits(card, print) && !found.iter().any(|(p, c)| p == print && c.is_none()) {
                    found.push((print.to_string(), None));
                }
            }
            for print in &deck {
                let Some(card) = cards.of_print(print) else {
                    continue;
                };
                if !fits(card, print) {
                    continue;
                }
                for (_, command, filters) in &searches {
                    if filters.iter().any(|f| f.passes(card)) {
                        found.push((print.clone(), Some(command.clone())));
                    }
                }
            }
            found
        };
        let xs = sources(&|card, print| want.fits(card, print).is_some());
        let candies = sources(&|card, _| rare_candy(card));
        // The Pokémon in play that can evolve now, by bottom card, top card and whether Active.
        let evolvable: Vec<(Id, &Card, bool)> = me
            .active
            .iter()
            .map(|pk| (pk, true))
            .chain(me.bench.iter().map(|pk| (pk, false)))
            .filter(|(pk, _)| s.can_evolve_now(pk.stack[0]))
            .filter_map(|(pk, active)| Some((pk.stack[0], s.card(*pk.stack.last()?)?, active)))
            .collect();
        for (print, search) in &xs {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            let Some(position) = want.fits(card, print) else {
                continue;
            };
            let mut ways: Vec<(Id, Vec<Put>)> = Vec::new();
            if card.is_basic_pokemon() {
                ways.push((Id::MAX, vec![(search.as_ref(), PutStep::Bench)]));
            }
            for &(bottom, top, active) in &evolvable {
                if !fits_place(active) {
                    continue;
                }
                if card.evolves_from.as_deref() == Some(top.name.as_str()) {
                    ways.push((bottom, vec![(search.as_ref(), PutStep::Evolve(bottom))]));
                }
                if top.is_basic_pokemon() && skips_stage_1(cards, card, &top.name) {
                    for (candy, candy_search) in &candies {
                        if search.is_some() && candy_search.is_some() && search == candy_search {
                            continue;
                        }
                        ways.push((
                            bottom,
                            vec![
                                (search.as_ref(), PutStep::Find),
                                (candy_search.as_ref(), PutStep::Candy(candy.clone())),
                            ],
                        ));
                    }
                }
            }
            for (bottom, steps) in ways {
                if let Some(c) = self.put_into_play(s, print, position, bottom, &steps)? {
                    out.push(c);
                }
            }
        }
        Ok(out)
    }

    /// Plays the steps that put the card (`print`) into play as X onto the Pokémon `bottom`
    /// (`Id::MAX`: benched), each after its search. None when the engine doesn't allow one.
    fn put_into_play(
        &self,
        s: &Session<'c>,
        print: &str,
        position: u8,
        bottom: Id,
        steps: &[Put],
    ) -> Result<Option<Candidate<'c>>, SolveError> {
        let mut at = s.clone();
        let mut prefix = Vec::new();
        let candy_print = steps.iter().find_map(|(_, step)| match step {
            PutStep::Candy(p) => Some(p.clone()),
            _ => None,
        });
        let mut keep = self.keep.clone();
        keep.extend(self.in_hand(s, print));
        if let Some(candy) = &candy_print {
            keep.extend(self.in_hand(s, candy));
        }
        let ctx = Ctx {
            x: bottom,
            position,
            evolve_to: Some(print.to_string()),
            keep,
            ..Ctx::default()
        };
        let go = |at: &mut Session<'c>, prefix: &mut Vec<Played>, command: Command, ctx: &Ctx| {
            self.run(at, prefix, command, ctx)
                .map(|ran| ran == Ran::Done && matches!(at.pause(), Pause::Commands(_)))
        };
        let mut x = bottom;
        for (search, step) in steps {
            if let Some(command) = search {
                let find = match step {
                    PutStep::Candy(candy) => candy.clone(),
                    _ => print.to_string(),
                };
                let ctx = Ctx {
                    find: Some(find),
                    ..ctx.clone()
                };
                if !go(&mut at, &mut prefix, (*command).clone(), &ctx)? {
                    return Ok(None);
                }
            }
            let command = match step {
                PutStep::Find => continue,
                PutStep::Bench => {
                    let Some(card) = self.in_hand(&at, print) else {
                        return Ok(None);
                    };
                    x = card;
                    Command::PlayBasic { card }
                }
                PutStep::Evolve(onto) => {
                    let Some(card) = self.in_hand(&at, print) else {
                        return Ok(None);
                    };
                    Command::Evolve { card, onto: *onto }
                }
                PutStep::Candy(candy) => {
                    let Some(card) = self.in_hand(&at, candy) else {
                        return Ok(None);
                    };
                    Command::PlayCard { card }
                }
            };
            let ctx = Ctx { x, ..ctx.clone() };
            if !go(&mut at, &mut prefix, command, &ctx)? {
                return Ok(None);
            }
        }
        // The engine put the card on X.
        let on_x = self
            .top_of(&at, x)
            .is_some_and(|top| at.state().print_of(top) == Some(print));
        Ok(on_x.then(|| Candidate {
            at,
            prefix,
            put: Some(print.to_string()),
            searched: steps.iter().any(|(search, _)| search.is_some()),
            x,
            position,
            variant: false,
            off: None,
            unblocked: Vec::new(),
        }))
    }

    /// The In play piece's outs, by the print of the card that fits: for each such card the
    /// player could still use this turn (in the hand or the deck) with a way to put it into
    /// play (a Basic; a Pokémon in play that can evolve into it now; a Basic in play Rare Candy
    /// can evolve into it now, with a Rare Candy left): the card, Rare Candy for the last way,
    /// and the searches that find either in the deck.
    fn in_play_outs(&self, s: &Session, want: Want) -> Vec<(Print, Vec<Out>)> {
        let state = s.state();
        let cards = self.search.cards;
        let me = &state.players[self.player as usize];
        let supporter_played = supporter_played_this_turn(state, cards, self.player);
        let usable = |card: &Card| !card.is_supporter() || !supporter_played;
        let available = self.available(s);
        let candies: Vec<&(Print, OutPlace)> = available
            .iter()
            .filter(|(p, _)| cards.of_print(p).is_some_and(|c| usable(c) && rare_candy(c)))
            .collect();
        let evolvable: Vec<&Card> = me
            .active
            .iter()
            .filter(|_| want.place() != Place::Bench)
            .chain(&me.bench)
            .filter(|pk| s.can_evolve_now(pk.stack[0]))
            .filter_map(|pk| s.card(*pk.stack.last()?))
            .collect();
        let searches_for = |card: &Card| -> Vec<Out> {
            available
                .iter()
                .filter(|(p, _)| {
                    cards
                        .of_print(p)
                        .is_some_and(|c| usable(c) && deck_searches(c).iter().any(|f| f.passes(card)))
                })
                .map(|(p, place)| new_out(cards, p, *place, OutKind::Search))
                .collect()
        };
        let mut out: Vec<(Print, Vec<Out>)> = Vec::new();
        for (print, place) in &available {
            let Some(card) = cards.of_print(print).filter(|c| want.fits(c, print).is_some()) else {
                continue;
            };
            let evolves = evolvable
                .iter()
                .any(|top| card.evolves_from.as_deref() == Some(top.name.as_str()));
            let candy = !candies.is_empty()
                && evolvable
                    .iter()
                    .any(|top| top.is_basic_pokemon() && skips_stage_1(cards, card, &top.name));
            if !(card.is_basic_pokemon() || evolves || candy) {
                continue;
            }
            let mut outs = vec![new_out(cards, print, *place, OutKind::Named)];
            if *place == OutPlace::Deck {
                outs.extend(searches_for(card));
            }
            if candy {
                for (p, at) in &candies {
                    outs.push(new_out(cards, p, *at, OutKind::Named));
                    if *at == OutPlace::Deck
                        && let Some(c) = cards.of_print(p)
                    {
                        outs.extend(searches_for(c));
                    }
                }
            }
            match out.iter_mut().find(|(p, _)| p == print) {
                Some((_, all)) => {
                    for o in outs {
                        add_out(all, &o);
                    }
                }
                None => {
                    let mut all = Vec::new();
                    for o in outs {
                        add_out(&mut all, &o);
                    }
                    out.push((print.clone(), all));
                }
            }
        }
        out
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

    fn pieces(&self, s: &Session, x: Id, position: u8, want: Want) -> Pieces {
        let me = &s.state().players[self.player as usize];
        let active = me.active.as_ref().filter(|pk| pk.stack[0] == x);
        let Some(attack) = want.attack() else {
            // An In play part: X Active only for the Active Spot.
            return Pieces {
                active: active.is_some() || want.place() != Place::Active,
                short: 0,
                stopped: false,
                condition: false,
            };
        };
        let condition = active.is_some_and(|pk| {
            matches!(
                pk.conditions.rotation,
                Some(ConditionKind::Asleep | ConditionKind::Paralyzed)
            )
        });
        Pieces {
            active: active.is_some(),
            short: self.short(s, x, position, &[]),
            stopped: condition || s.lockouts(self.player).attack_locked(x, attack),
            condition,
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
                    // A discard that would take a card the plan or the goal keeps.
                    if picks.len() < choice.min as usize {
                        return Ok(Ran::NotAllowed);
                    }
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
            ChoiceKind::Benched | ChoiceKind::Promote => {
                let to = ctx.to.unwrap_or(ctx.x);
                choice.options.iter().find(|o| **o == Pick::Card(to)).cloned()
            }
            ChoiceKind::InPlay => choice.options.iter().find(|o| **o == Pick::Card(ctx.x)).cloned(),
            ChoiceKind::Discard if ctx.scrap => {
                // Every Tool on the opponent's Pokémon the effect may take.
                let theirs = &state.players[1 - self.player as usize];
                return choice
                    .options
                    .iter()
                    .filter(|o| {
                        matches!(o, Pick::Card(id) if theirs
                            .active
                            .iter()
                            .chain(&theirs.bench)
                            .any(|pk| pk.attached.contains(id)))
                    })
                    .take(choice.max as usize)
                    .cloned()
                    .collect();
            }
            ChoiceKind::Mode => self.switch_mode(s, choice, ctx),
            ChoiceKind::Evolution => ctx.evolve_to.as_ref().and_then(|to| {
                choice
                    .options
                    .iter()
                    .find(|o| matches!(o, Pick::Card(id) if state.print_of(*id) == Some(to.as_str())))
                    .cloned()
            }),
            ChoiceKind::Discard => {
                // Never a card the plan or the goal keeps; cards with no part in a way first.
                let mut options: Vec<&Pick> = choice
                    .options
                    .iter()
                    .filter(
                        |o| !matches!(o, Pick::Card(id) if ctx.keep.contains(id) || self.keep.contains(id)),
                    )
                    .collect();
                options.sort_by_key(|o| match o {
                    Pick::Card(id) => s.card(*id).is_some_and(has_a_way),
                    _ => false,
                });
                return options.into_iter().take(min).cloned().collect();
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

/// Turning effects off (ticket M6b 11, `docs/solver.md`, "Can attack goal (M6b)", "Turning
/// effects off"): a play that turns off what blocks a piece or an out makes the candidate
/// again from after it. The plays, by DSL word: a Stadium from the hand (it replaces the one
/// in play: Nighttime Mine's {C} more, or Festival Grounds curing X); a card that discards
/// Tools, taking the opponent's (Tool Scrapper on their Genesect); X switched out of the
/// Active Spot by a switching card or the retreat, to each Benched Pokémon, while something
/// stops it or an Ability of the Active is removed (Flutter Mane); and the attachment onto an
/// Asleep or Paralyzed X with nothing attached, alone or after the Stadium (Festival Grounds
/// cures a Pokémon with Energy). A play is kept only when the engine shows it turned off what
/// blocked: a short unit less, X no longer stopped, a cheaper retreat while X isn't Active, or
/// a play of a way's card (or a drawing, searching or attaching Ability) the engine refused
/// before and allows after; a Stadium or a Tool discard must leave no piece worse.
impl<'c> Rules<'_, 'c> {
    fn off_variants(&self, c: &Candidate<'c>, want: Want) -> Result<Vec<Candidate<'c>>, SolveError> {
        if c.variant || want.attack().is_none() {
            return Ok(Vec::new());
        }
        let s = &c.at;
        let state = s.state();
        let me = &state.players[self.player as usize];
        let before = self.pieces(s, c.x, c.position, want);
        let legal = s.legal_commands();
        let allowed = |command: &Command| legal.iter().any(|(c, v)| c == command && v.is_ok());
        let ctx = Ctx {
            x: c.x,
            position: c.position,
            keep: self.keep.clone(),
            ..Ctx::default()
        };
        // Each play: its command, how its choices are answered, its card and whether it
        // switches X out.
        let mut plays: Vec<(Command, Ctx, Option<Print>, bool)> = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for &id in &me.hand {
            let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                continue;
            };
            let command = Command::PlayCard { card: id };
            if seen.contains(&print) || self.keep.contains(&id) || !allowed(&command) {
                continue;
            }
            if card.is_stadium() {
                seen.push(print);
                plays.push((command, ctx.clone(), Some(print.to_string()), false));
            } else if discards_tools(card) {
                seen.push(print);
                let ctx = Ctx {
                    scrap: true,
                    ..ctx.clone()
                };
                plays.push((command, ctx, Some(print.to_string()), false));
            }
        }
        let active = me.active.as_ref().map(|pk| pk.stack[0]);
        let ability_removed = self.active_ability_removed(s);
        if (before.stopped && active == Some(c.x)) || ability_removed {
            for pk in &me.bench {
                let to = pk.stack[0];
                let mut seen: Vec<&str> = Vec::new();
                for &id in &me.hand {
                    let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                        continue;
                    };
                    let command = Command::PlayCard { card: id };
                    if seen.contains(&print)
                        || self.keep.contains(&id)
                        || !switching(card)
                        || !allowed(&command)
                    {
                        continue;
                    }
                    seen.push(print);
                    let ctx = Ctx {
                        to: Some(to),
                        ..ctx.clone()
                    };
                    plays.push((command, ctx, Some(print.to_string()), true));
                }
                let retreat = Command::Retreat { to };
                if allowed(&retreat) {
                    plays.push((retreat, ctx.clone(), None, true));
                }
            }
        }
        let cure_by_attaching = |at: &Session| {
            self.pieces(at, c.x, c.position, want).condition
                && !energy_attached_this_turn(at.state(), self.player)
                && self.units_on(at, c.x).is_some_and(|(_, units)| units.is_empty())
        };
        let energy_in_hand = |at: &Session| -> Vec<Id> {
            let state = at.state();
            let mut out: Vec<Id> = Vec::new();
            for &id in &state.players[self.player as usize].hand {
                let fresh = !out.iter().any(|&e| state.print_of(e) == state.print_of(id));
                if fresh
                    && !self.keep.contains(&id)
                    && at.card(id).is_some_and(|card| card.kind == Kind::Energy)
                {
                    out.push(id);
                }
            }
            out
        };
        if cure_by_attaching(s) {
            for card in energy_in_hand(s) {
                plays.push((
                    Command::AttachEnergy { card, onto: c.x },
                    ctx.clone(),
                    None,
                    false,
                ));
            }
        }
        let go = |at: &mut Session<'c>, prefix: &mut Vec<Played>, command: Command, ctx: &Ctx| {
            self.run(at, prefix, command, ctx)
                .map(|ran| ran == Ran::Done && matches!(at.pause(), Pause::Commands(_)))
        };
        let mut out: Vec<Candidate<'c>> = Vec::new();
        for (command, ctx, off, switch_out) in plays {
            let attaching = matches!(command, Command::AttachEnergy { .. });
            let mut at = s.clone();
            let mut prefix = c.prefix.clone();
            if !go(&mut at, &mut prefix, command, &ctx)? {
                continue;
            }
            let mut tries = vec![(at, prefix)];
            // Still Asleep or Paralyzed with nothing attached: the attachment onto X too.
            if !attaching && cure_by_attaching(&tries[0].0) {
                let (at0, prefix0) = tries[0].clone();
                for card in energy_in_hand(&at0) {
                    let mut at = at0.clone();
                    let mut prefix = prefix0.clone();
                    let attach = Command::AttachEnergy { card, onto: c.x };
                    if go(&mut at, &mut prefix, attach, &ctx)? {
                        tries.push((at, prefix));
                    }
                }
            }
            for (at, prefix) in tries {
                let after = self.pieces(&at, c.x, c.position, want);
                let unblocked = self.unblocked(s, &at);
                let cleared = before.stopped && !after.stopped;
                let gains = if switch_out {
                    cleared || !unblocked.is_empty()
                } else {
                    let worse = (after.stopped && !before.stopped) || after.short > before.short;
                    let cheaper = !after.active
                        && continuous::retreat_cost(&at, self.player)
                            < continuous::retreat_cost(s, self.player);
                    !worse && (cleared || after.short < before.short || cheaper || !unblocked.is_empty())
                };
                if gains
                    && !out
                        .iter()
                        .any(|v| v.prefix.len() == prefix.len() && v.at.state() == at.state())
                {
                    out.push(Candidate {
                        at,
                        prefix,
                        put: c.put.clone(),
                        searched: c.searched,
                        x: c.x,
                        position: c.position,
                        variant: true,
                        off: off.clone(),
                        unblocked,
                    });
                }
            }
        }
        Ok(out)
    }

    /// The plays the engine refused at `before` and allows at `after`: a card of the hand with
    /// a part in a way, or an Ability that draws, searches or attaches Energy.
    fn unblocked(&self, before: &Session, after: &Session) -> Vec<Command> {
        let refused: Vec<Command> = before
            .legal_commands()
            .into_iter()
            .filter(|(_, verdict)| verdict.is_err())
            .map(|(command, _)| command)
            .collect();
        after
            .legal_commands()
            .into_iter()
            .filter(|(command, verdict)| verdict.is_ok() && refused.contains(command))
            .map(|(command, _)| command)
            .filter(|command| match command {
                Command::PlayCard { card } => after.card(*card).is_some_and(has_a_way),
                Command::UseAbility { pokemon } => self
                    .top_of(after, *pokemon)
                    .and_then(|top| after.card(top))
                    .is_some_and(|card| {
                        plain_draw_ability(card).is_some()
                            || attaches(card).is_some()
                            || !deck_searches(card).is_empty()
                    }),
                _ => false,
            })
            .collect()
    }

    /// Whether an Ability of the player's Active is removed (Flutter Mane's Midnight
    /// Fluttering).
    fn active_ability_removed(&self, s: &Session) -> bool {
        let Some(pokemon) = s.state().players[self.player as usize]
            .active
            .as_ref()
            .map(|pk| pk.stack[0])
        else {
            return false;
        };
        s.legal_commands().iter().any(|(command, verdict)| {
            *command == Command::UseAbility { pokemon } && *verdict == Err(Reason::AbilitiesRemoved)
        })
    }

    /// Whether a Stadium is in play and the deck holds one of another name, which would
    /// replace it once drawn.
    fn stadium_in_deck_may_help(&self, s: &Session) -> bool {
        let state = s.state();
        let cards = self.search.cards;
        let in_play: Vec<&str> = state
            .stadium
            .iter()
            .filter_map(|&id| s.card(id))
            .map(|c| c.name.as_str())
            .collect();
        !in_play.is_empty()
            && known_deck(s, self.player).iter().any(|(print, n)| {
                *n > 0
                    && cards
                        .of_print(print)
                        .is_some_and(|card| card.is_stadium() && !in_play.contains(&card.name.as_str()))
            })
    }

    /// Whether a card that turns an effect off (a Stadium, a switching card, a card that
    /// discards Tools) is left in the deck, for a draw to find.
    fn off_cards_in_deck(&self, s: &Session) -> bool {
        let cards = self.search.cards;
        known_deck(s, self.player).iter().any(|(print, n)| {
            *n > 0
                && cards
                    .of_print(print)
                    .is_some_and(|card| card.is_stadium() || switching(card) || discards_tools(card))
        })
    }
}

/// The draws (ticket M6b 10, `docs/solver.md`, "Can attack goal (M6b)", "Draws on pieces"):
/// M6a's rules 3 to 5 and 7 on the pieces. Each shuffle-and-draw Supporter in the hand is an
/// option, after the plays before the shuffle (a candidate put into play from the hand, the
/// manual attachment of an Energy card that fills its short units, then every harmless Item);
/// each drawing Ability usable now is an option. Each draw splits into draw groups keyed by
/// the cards of the ways left (`tracked`), and in each group the rules run again.
impl<'c> Rules<'_, 'c> {
    /// The best of `best` (the line with no draw, if any) and each draw's line.
    fn with_draws(&self, s: &Session<'c>, best: Option<LineStep>) -> Result<Option<LineStep>, SolveError> {
        let mut lines: Vec<(OptionPlay, Print, LineStep)> = Vec::new();
        if let Some(line) = best.as_ref().filter(|line| line.odds() > 0.0) {
            let (play, print) = first_play(s, line);
            lines.push((play, print, line.clone()));
        }
        for line in self.draw_lines(s)? {
            if line.odds() > 0.0 {
                let (play, print) = first_play(s, &line);
                lines.push((play, print, line));
            }
        }
        Ok(if lines.is_empty() {
            best
        } else {
            Some(one_or_options(s, lines))
        })
    }

    /// A draw group's line: the goal holds, or the best line from there, draws included.
    fn group_line(&self, s: &Session<'c>) -> Result<LineStep, SolveError> {
        if self.search.holds(s) {
            return Ok(LineStep::End { reached: true });
        }
        if !matches!(s.pause(), Pause::Commands(p) if *p == self.player) {
            return Ok(LineStep::End { reached: false });
        }
        let mut best: Option<LineStep> = None;
        for want in alternatives(self.search.goal) {
            let alt = self.alternative(s, want)?;
            if let Some(line) = alt.line
                && best.as_ref().is_none_or(|b| line.odds() > b.odds())
            {
                best = Some(line);
            }
        }
        // No way left for any piece: no draw can help (pruning).
        if best.as_ref().is_some_and(|b| b.odds() < 1.0) {
            best = self.with_draws(s, best)?;
        }
        Ok(best
            .filter(|line| line.odds() > 0.0)
            .unwrap_or(LineStep::End { reached: false }))
    }

    /// Each draw option's line: each shuffle-and-draw Supporter in the hand (by print), after
    /// each way of playing before its shuffle, and each drawing Ability usable now (by name).
    fn draw_lines(&self, s: &Session<'c>) -> Result<Vec<LineStep>, SolveError> {
        let state = s.state();
        let cards = self.search.cards;
        let me = &state.players[self.player as usize];
        let legal: Vec<Command> = s
            .legal_commands()
            .into_iter()
            .filter(|(_, verdict)| verdict.is_ok())
            .map(|(command, _)| command)
            .collect();
        let ctx = Ctx {
            keep: self.keep.clone(),
            ..Ctx::default()
        };
        let mut out = Vec::new();
        // An `and`'s In hand cards would go back into the deck with the hand.
        if self.keep.is_empty() && !supporter_played_this_turn(state, cards, self.player) {
            let mut seen: Vec<&str> = Vec::new();
            for &card in &me.hand {
                let Some(print) = state.print_of(card) else {
                    continue;
                };
                if seen.contains(&print)
                    || draw_range(cards, state, self.player, print).is_none()
                    || !legal.contains(&Command::PlayCard { card })
                {
                    continue;
                }
                seen.push(print);
                let name = s.card(card).map_or_else(String::new, |c| c.name.clone());
                for (mut at, mut steps) in self.before_the_shuffle(s, card)? {
                    if self.run(&mut at, &mut steps, Command::PlayCard { card }, &ctx)? != Ran::Done {
                        continue;
                    }
                    let Pause::Chance(chance) = at.pause().clone() else {
                        continue;
                    };
                    let end = self.draw(&at, &chance, &name)?;
                    out.push(chain(steps, end));
                }
            }
        }
        let mut used: Vec<&str> = Vec::new();
        for pk in me.active.iter().chain(&me.bench) {
            let command = Command::UseAbility { pokemon: pk.stack[0] };
            let Some(top) = pk.stack.last().and_then(|&id| s.card(id)) else {
                continue;
            };
            if used.contains(&top.name.as_str())
                || plain_draw_ability(top).is_none()
                || !legal.contains(&command)
            {
                continue;
            }
            used.push(&top.name);
            let mut at = s.clone();
            let mut steps = Vec::new();
            if self.run(&mut at, &mut steps, command, &ctx)? != Ran::Done {
                continue;
            }
            let Pause::Chance(chance) = at.pause().clone() else {
                continue;
            };
            let end = self.draw(&at, &chance, &top.name)?;
            out.push(chain(steps, end));
        }
        // A drawing Ability removed while its holder is Active (Flutter Mane), used after a
        // play that switches it out (M6b 11), once per Ability and switching play.
        if self.active_ability_removed(s) {
            let mut tried: Vec<(String, Option<Print>)> = Vec::new();
            for want in alternatives(self.search.goal) {
                for c in self.candidates(s, want)? {
                    if c.searched {
                        continue;
                    }
                    for v in self.off_variants(&c, want)? {
                        for command in &v.unblocked {
                            let Command::UseAbility { pokemon } = command else {
                                continue;
                            };
                            let Some(top) = self.top_of(&v.at, *pokemon).and_then(|id| v.at.card(id)) else {
                                continue;
                            };
                            let key = (top.name.clone(), v.off.clone());
                            if plain_draw_ability(top).is_none() || tried.contains(&key) {
                                continue;
                            }
                            tried.push(key);
                            let mut at = v.at.clone();
                            let mut steps = v.prefix.clone();
                            if self.run(&mut at, &mut steps, command.clone(), &ctx)? != Ran::Done {
                                continue;
                            }
                            let Pause::Chance(chance) = at.pause().clone() else {
                                continue;
                            };
                            let end = self.draw(&at, &chance, &top.name)?;
                            out.push(chain(steps, end));
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// The ways of playing before the shuffle of `supporter`: for each candidate put into play
    /// from the hand or already there (no search: rule 3's searches played or kept aren't
    /// built for pieces), its steps and the manual attachment of an Energy card in the hand
    /// that fills its short units when nothing else could fill them (no acceleration); with no
    /// such attachment, nothing first too. Then every harmless Item in the hand (thin before
    /// the shuffle). A card kept for the shuffle goes back into the deck, and a way's card
    /// counted up to its cap (`tracked`) must not, or a later draw would read what an earlier
    /// one counted together.
    fn before_the_shuffle(
        &self,
        s: &Session<'c>,
        supporter: Id,
    ) -> Result<Vec<(Session<'c>, Vec<Played>)>, SolveError> {
        let mut variants: Vec<(Session<'c>, Vec<Played>)> = Vec::new();
        let mut attached = false;
        for want in alternatives(self.search.goal) {
            for c in self.candidates(s, want)? {
                if c.searched {
                    continue;
                }
                let pieces = self.pieces(&c.at, c.x, c.position, want);
                let turn = self.turn(&c.at);
                if pieces.stopped && pieces.active && turn.attach_unused {
                    variants.extend(self.attach_to_the_bench(&c, supporter)?);
                }
                let mut at = c.at.clone();
                let mut steps = c.prefix.clone();
                if turn.attach_unused && pieces.short > 0 && !turn.accelerates {
                    let state = at.state();
                    let energy = state.players[self.player as usize]
                        .hand
                        .iter()
                        .copied()
                        .find(|&id| {
                            id != supporter
                                && !self.keep.contains(&id)
                                && at.card(id).is_some_and(|card| {
                                    card.kind == Kind::Energy
                                        && cards::attach_script(card).is_none()
                                        && self.short(&at, c.x, c.position, &[card]) < pieces.short
                                })
                        });
                    if let Some(card) = energy {
                        let ctx = Ctx {
                            x: c.x,
                            position: c.position,
                            keep: self.keep.clone(),
                            ..Ctx::default()
                        };
                        let command = Command::AttachEnergy { card, onto: c.x };
                        if self.run(&mut at, &mut steps, command, &ctx)? != Ran::Done
                            || !matches!(at.pause(), Pause::Commands(_))
                        {
                            continue;
                        }
                        attached = true;
                    }
                }
                if !steps.is_empty() && at.state().players[self.player as usize].hand.contains(&supporter) {
                    variants.push((at, steps));
                }
            }
        }
        if !attached {
            variants.insert(0, (s.clone(), Vec::new()));
        }
        for (at, steps) in &mut variants {
            self.thin(at, steps, supporter)?;
        }
        Ok(variants)
    }

    /// For an X something stops in the Active Spot (M6b 11): the attachment of each Basic
    /// Energy card in the hand onto each Benched Pokémon before the shuffle, for the retreat
    /// back once X is switched out.
    fn attach_to_the_bench(
        &self,
        c: &Candidate<'c>,
        supporter: Id,
    ) -> Result<Vec<(Session<'c>, Vec<Played>)>, SolveError> {
        let state = c.at.state();
        let me = &state.players[self.player as usize];
        let mut energy: Vec<Id> = Vec::new();
        for &id in &me.hand {
            let fresh = !energy.iter().any(|&e| state.print_of(e) == state.print_of(id));
            let basic =
                c.at.card(id)
                    .is_some_and(|card| card.kind == Kind::Energy && cards::attach_script(card).is_none());
            if fresh && basic && id != supporter && !self.keep.contains(&id) {
                energy.push(id);
            }
        }
        let ctx = Ctx {
            keep: self.keep.clone(),
            ..Ctx::default()
        };
        let mut out = Vec::new();
        for pk in &me.bench {
            for &card in &energy {
                let mut at = c.at.clone();
                let mut steps = c.prefix.clone();
                let command = Command::AttachEnergy {
                    card,
                    onto: pk.stack[0],
                };
                if self.run(&mut at, &mut steps, command, &ctx)? == Ran::Done
                    && matches!(at.pause(), Pause::Commands(_))
                {
                    out.push((at, steps));
                }
            }
        }
        Ok(out)
    }

    /// Thin before the shuffle: plays every harmless Item in the hand, one no way left reads
    /// (`tracked`) whose effect moves no card between zones, and a Basic Energy card onto the
    /// Active when no way left reads the turn's attachment, while nothing in the decklist
    /// reads the hand's or the deck's size (`thin.rs`, the coupling argument: the card would
    /// go back into the deck and only make it bigger).
    fn thin(&self, s: &mut Session<'c>, steps: &mut Vec<Played>, supporter: Id) -> Result<(), SolveError> {
        if self.reads_sizes(s) {
            return Ok(());
        }
        let ctx = Ctx {
            keep: self.keep.clone(),
            ..Ctx::default()
        };
        let mut tried: Vec<Id> = Vec::new();
        loop {
            let Some(command) = self.next_thin(s, supporter, &tried) else {
                return Ok(());
            };
            let (Command::PlayCard { card } | Command::AttachEnergy { card, .. }) = command else {
                return Ok(());
            };
            tried.push(card);
            let mut at = s.clone();
            let mut more = Vec::new();
            if self.run(&mut at, &mut more, command, &ctx)? == Ran::Done
                && matches!(at.pause(), Pause::Commands(_))
            {
                *s = at;
                steps.extend(more);
            }
        }
    }

    /// `thin`'s next play, `tried` left out: a harmless Item in the hand, else a Basic Energy
    /// card onto the Active when no way left reads the turn's attachment.
    fn next_thin(&self, s: &Session, supporter: Id, tried: &[Id]) -> Option<Command> {
        let tracked = self.tracked(s);
        let required = self.search.required(s);
        let state = s.state();
        let item = state.players[self.player as usize]
            .hand
            .iter()
            .copied()
            .find(|&id| {
                let Some(card) = s.card(id) else { return false };
                let harmless = card.trainer.as_deref() == Some("Item")
                    && cards::of(&card.id)
                        .and_then(|def| def.effect.script())
                        .is_some_and(|script| harmless_script(script) && !script.steps.is_empty())
                    && state.print_of(id).is_some_and(|p| tracked.cap(p).is_none())
                    && !required.card(card);
                id != supporter && !self.keep.contains(&id) && !tried.contains(&id) && harmless
            });
        // An Energy card when no way left reads the turn's attachment, onto the Active.
        let me = &state.players[self.player as usize];
        let energy = (!tracked.attachment_read && !energy_attached_this_turn(state, self.player))
            .then(|| {
                me.hand.iter().copied().find(|&id| {
                    id != supporter
                        && !self.keep.contains(&id)
                        && !tried.contains(&id)
                        && s.card(id).is_some_and(|card| {
                            card.kind == Kind::Energy
                                && cards::attach_script(card).is_none()
                                && !required.card(card)
                        })
                        && state.print_of(id).is_some_and(|p| tracked.cap(p).is_none())
                })
            })
            .flatten();
        match (item, energy, me.active.as_ref()) {
            (Some(card), _, _) => Some(Command::PlayCard { card }),
            (None, Some(card), Some(active)) => Some(Command::AttachEnergy {
                card,
                onto: active.stack[0],
            }),
            _ => None,
        }
    }

    /// Whether a card of the decklist reads the hand's or the deck's size.
    fn reads_sizes(&self, s: &Session) -> bool {
        self.decklist(s).iter().any(|print| {
            self.search
                .cards
                .of_print(print)
                .and_then(|card| cards::of(&card.id))
                .is_some_and(|def| {
                    scripts_of(&def.effect).iter().any(|script| {
                        script
                            .costs
                            .iter()
                            .chain(&script.steps)
                            .any(|e| e.walk().any(|f| f.reads_sizes))
                    })
                })
        })
    }

    /// The cards the ways left read at `s`, for a draw's groups (`docs/solver.md`, "Draws on
    /// pieces"): a superset of what the rules read from here to the end of the turn, from the
    /// decklist, so it only shrinks as the turn goes on:
    /// - the In hand parts' kept cards;
    /// - the cards that can be X, and Rare Candy when one is an evolution;
    /// - for a part in the Active Spot with X not there, the switching cards (a Supporter while
    ///   the turn's isn't played or being played);
    /// - while the attachment is unused, each Energy card that fills a unit X is short of (X in
    ///   play, or a card that can be X with nothing attached): exactly while the decklist
    ///   accelerates; otherwise up to the one card the attachment can use, none when the hand
    ///   holds one of its print already. So is each Energy card while the retreat may need the
    ///   attachment (X not Active, the retreat not made, and some X not short or not yet in
    ///   play);
    /// - while X is short, the cards that attach Energy by their effect;
    /// - the searches that find any of these.
    ///
    /// The draw groups also track the outs (`outs.rs`: draws, the requirements of the outs not
    /// spent) and every card whose effect moves cards.
    fn tracked(&self, s: &Session) -> PiecesTracked {
        let state = s.state();
        let cards = self.search.cards;
        let me = &state.players[self.player as usize];
        let spent = supporter_spent_or_playing(state, cards, self.player);
        let usable = |card: &Card| !card.is_supporter() || !spent;
        let decklist: Vec<(Print, &Card)> = self
            .decklist(s)
            .into_iter()
            .filter_map(|p| {
                let card = cards.of_print(&p)?;
                Some((p, card))
            })
            .collect();
        let in_hand = |print: &str| me.hand.iter().any(|&id| state.print_of(id) == Some(print));
        let attach_unused = !energy_attached_this_turn(state, self.player);
        let accelerates = decklist.iter().any(|(_, c)| usable(c) && attaches(c).is_some());
        let mut tracked = PiecesTracked::default();
        let add = |tracked: &mut PiecesTracked, print: &str, cap: Option<u32>| {
            match tracked.prints.iter_mut().find(|(p, _)| p == print) {
                // Exactly wins over a cap.
                Some((_, old)) => {
                    if cap.is_none() {
                        *old = None;
                    }
                }
                None => tracked.prints.push((print.to_string(), cap)),
            }
        };
        for &id in &self.keep {
            if let Some(print) = state.print_of(id) {
                add(&mut tracked, print, None);
            }
        }
        let in_play: Vec<(Id, &Card, bool)> = me
            .active
            .iter()
            .map(|pk| (pk, true))
            .chain(me.bench.iter().map(|pk| (pk, false)))
            .filter_map(|(pk, active)| Some((pk.stack[0], s.card(*pk.stack.last()?)?, active)))
            .collect();
        for want in alternatives(self.search.goal) {
            let fitting: Vec<(&Print, &Card, u8)> = decklist
                .iter()
                .filter_map(|(p, c)| Some((p, *c, want.fits(c, p)?)))
                .collect();
            for (print, _, _) in &fitting {
                add(&mut tracked, print, None);
            }
            if fitting.iter().any(|(_, c, _)| !c.is_basic_pokemon()) {
                for (print, card) in &decklist {
                    if rare_candy(card) {
                        add(&mut tracked, print, None);
                    }
                }
            }
            let xs: Vec<(Id, u8, bool)> = in_play
                .iter()
                .filter_map(|&(bottom, top, active)| {
                    let print = state.print_of(self.top_of(s, bottom)?)?;
                    Some((bottom, want.fits(top, print)?, active))
                })
                .collect();
            let x_active = xs.iter().any(|&(_, _, active)| active);
            // Another X may still come into play: a card that can be X left in the deck or
            // the hand.
            let deck = known_deck(s, self.player);
            let more_xs = fitting
                .iter()
                .any(|(p, _, _)| in_hand(p) || deck.iter().any(|(q, n)| q == *p && *n > 0));
            if want.place() == Place::Active && (!x_active || xs.len() > 1 || more_xs) {
                for (print, card) in &decklist {
                    if usable(card) && switching(card) {
                        add(&mut tracked, print, None);
                    }
                }
            }
            // The units each X (in play, or a card that can be X left in the hand or the
            // deck, with nothing attached) is short of, and the Energy cards that fill one.
            let mut short_any = false;
            let mut all_short = want.attack().is_some();
            let mut fills: Vec<&Print> = Vec::new();
            if want.attack().is_some() {
                for &(x, position, _) in &xs {
                    let short = self.short(s, x, position, &[]);
                    short_any |= short > 0;
                    all_short &= short > 0;
                    for (print, card) in &decklist {
                        if card.kind == Kind::Energy
                            && short > 0
                            && self.short(s, x, position, &[card]) < short
                        {
                            fills.push(print);
                        }
                    }
                }
                for (print, card, position) in &fitting {
                    let left = in_hand(print) || deck.iter().any(|(q, n)| q == *print && *n > 0);
                    let Some(cost) = card.attacks.get(*position as usize).map(|a| &a.cost) else {
                        continue;
                    };
                    if !left {
                        continue;
                    }
                    let short = shortage(&[], cost);
                    short_any |= short > 0;
                    all_short = false;
                    for (print, energy) in &decklist {
                        let units = cards::energy_provided(energy, card);
                        if energy.kind == Kind::Energy && short > 0 && shortage(&units, cost) < short {
                            fills.push(print);
                        }
                    }
                }
            }
            // The retreat, when it needs the attachment onto the Active and the attachment
            // isn't X's (an Energy card that gives the units it needs).
            let active = me.active.as_ref().map(|pk| pk.stack[0]);
            let on_active = active.and_then(|a| self.units_on(s, a));
            let need = continuous::retreat_cost(s, self.player)
                .saturating_sub(on_active.as_ref().map_or(0, |(_, u)| u.len() as u32));
            let retreat_may = want.place() == Place::Active
                && !x_active
                && !retreated_this_turn(state, self.player)
                && attach_unused
                && need > 0
                && (accelerates || !all_short);
            if retreat_may && let Some((holder, _)) = &on_active {
                for (print, card) in &decklist {
                    let gives = cards::energy_provided(card, holder).len() as u32;
                    if card.kind == Kind::Energy && (accelerates || gives >= need) {
                        fills.push(print);
                    }
                }
            }
            if attach_unused && !fills.is_empty() {
                tracked.attachment_read = true;
                for print in fills {
                    if accelerates {
                        add(&mut tracked, print, None);
                    } else if !in_hand(print) {
                        add(&mut tracked, print, Some(1));
                    }
                }
            }
            if short_any && accelerates {
                for (print, card) in &decklist {
                    if usable(card) && attaches(card).is_some() {
                        add(&mut tracked, print, None);
                    }
                }
            }
            // Turning effects off (M6b 11): an X something stops, or an Ability of the Active
            // removed, reads the switching cards, the Stadiums (Festival Grounds) and every
            // Energy card (the attachment that cures, the retreat back).
            let stopped = want.attack().is_some()
                && xs
                    .iter()
                    .any(|&(x, position, _)| self.pieces(s, x, position, want).stopped);
            if stopped || self.active_ability_removed(s) {
                tracked.attachment_read |= attach_unused;
                for (print, card) in &decklist {
                    if (usable(card) && switching(card)) || card.is_stadium() || card.kind == Kind::Energy {
                        add(&mut tracked, print, None);
                    }
                }
            }
        }
        // A Stadium in play may be what blocks (Nighttime Mine): every Stadium replaces it. A
        // Tool in play may be (on Genesect): every card that discards Tools.
        let tool_in_play = state.players.iter().any(|p| {
            p.active.iter().chain(&p.bench).any(|pk| {
                pk.attached
                    .iter()
                    .any(|&id| s.card(id).is_some_and(Card::is_tool))
            })
        });
        for (print, card) in &decklist {
            if (!state.stadium.is_empty() && card.is_stadium()) || (tool_in_play && discards_tools(card)) {
                add(&mut tracked, print, None);
            }
        }
        // The searches that find a card tracked, to a fixpoint (a search for a search).
        loop {
            let found: Vec<&Card> = decklist
                .iter()
                .filter(|(p, _)| tracked.cap(p).is_some())
                .map(|(_, c)| *c)
                .collect();
            let mut changed = false;
            for (print, card) in &decklist {
                if tracked.cap(print).is_none()
                    && usable(card)
                    && deck_searches(card)
                        .iter()
                        .any(|f| found.iter().any(|c| f.passes(c)))
                {
                    add(&mut tracked, print, None);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        tracked
    }

    /// A draw split into its groups by the cards the ways left read, after the check that it
    /// counts together what every earlier draw counted as harmless.
    fn draw(&self, s: &Session<'c>, chance: &Chance, playing: &str) -> Result<LineStep, SolveError> {
        let tracked = self.tracked(s);
        let groups_of = |classes: bool| {
            self.search
                .draw_groups_for(s, chance, &[], true, classes, true, false, Some(&tracked))
        };
        let split_by = |draw: &Draw| {
            self.harmless.borrow().iter().find_map(|earlier| {
                let mut buckets = earlier
                    .iter()
                    .filter_map(|print| draw.bucket(print).ok().map(|b| (print, b)));
                let (first_print, first) = buckets.next()?;
                buckets
                    .find(|(_, b)| *b != first)
                    .map(|(print, b)| if b.is_none() { first_print } else { print }.clone())
            })
        };
        let Some(mut draw) = groups_of(true).or_else(|| groups_of(false)) else {
            return Ok(LineStep::End { reached: false });
        };
        let mut split = split_by(&draw);
        if split.is_some()
            && let Some(plain) = groups_of(false)
        {
            split = split_by(&plain);
            draw = plain;
        }
        if let Some(card) = split {
            return Err(SolveError::NotExact {
                card: self
                    .search
                    .cards
                    .of_print(&card)
                    .map_or_else(|| card.clone(), |c| c.name.clone()),
                draw: playing.to_string(),
            });
        }
        self.harmless.borrow_mut().push(draw.harmless_prints());
        let line = self.groups(s, &draw);
        self.harmless.borrow_mut().pop();
        line
    }

    /// The draw's groups, each valued by its example hand's line.
    fn groups(&self, s: &Session<'c>, draw: &Draw) -> Result<LineStep, SolveError> {
        let mut outcomes = Vec::new();
        let mut no_way = Others {
            count: 0,
            chance: 0.0,
            odds: 0.0,
        };
        let mut odds = 0.0;
        for group in draw.groups() {
            if group.chance == 0.0 {
                continue;
            }
            let count = self.positions.get() + 1;
            self.positions.set(count);
            if count > self.search.max_positions {
                return Err(SolveError::TooBig);
            }
            let example = draw.example(&group);
            let mut next = s.clone();
            let written = next.record().nodes.len();
            if next.call(example.clone()).is_err() {
                no_way.count += 1;
                no_way.chance += group.chance;
                continue;
            }
            let nodes = next.record().nodes[written..].to_vec();
            if let Some(top) = self.harmless.borrow_mut().last_mut() {
                *top = draw.harmless_prints_in(&group);
            }
            let line = self.group_line(&next)?;
            let value = line.odds();
            odds += group.chance * value;
            if value == 0.0 {
                no_way.count += 1;
                no_way.chance += group.chance;
                continue;
            }
            let named = draw.named(&group, &example);
            outcomes.push(ChanceBranch {
                outcome: example,
                picks: None,
                chance: group.chance,
                odds: value,
                nodes,
                next: Some(Box::new(line)),
                group: Some(draw.name(&group)),
                named: Some(named),
                groups: None,
                thinning: None,
            });
        }
        outcomes.sort_by(|a, b| b.chance.total_cmp(&a.chance));
        Ok(LineStep::Chance {
            odds,
            kind: if draw.prizes {
                ChanceStep::Prizes
            } else {
                ChanceStep::Draw
            },
            outcomes,
            others: None,
            no_way: (no_way.count > 0).then_some(no_way),
            report: Annex::default(),
        })
    }
}

/// The script of the card's activated Ability when it is a plain draw (Lunar Cycle).
fn plain_draw_ability(card: &Card) -> Option<&'static Script> {
    let CardEffect::Pokemon(pokemon) = &cards::of(&card.id)?.effect else {
        return None;
    };
    let ability = pokemon.ability.as_ref().filter(|a| a.trigger.is_none())?;
    plain_draw(&ability.script).then_some(&ability.script)
}

/// A candidate's ways left, after pruning.
struct Ways {
    /// A piece with no way left: the candidate can't reach the goal this turn.
    no_way: Option<Piece>,
    outs: Vec<Out>,
    /// The retreat way is left.
    retreat: bool,
}

/// A step that puts X into play, after the search that finds its card when it has one.
type Put<'a> = (Option<&'a Command>, PutStep);

/// What a step that puts X into play plays.
enum PutStep {
    /// The search finds X, played later by another step.
    Find,
    /// X benched.
    Bench,
    /// X evolves this Pokémon (its bottom card).
    Evolve(Id),
    /// Rare Candy of this print evolves X's Basic into X.
    Candy(Print),
}

/// Adds the out unless one of its print and place is there.
fn add_out(outs: &mut Vec<Out>, out: &Out) {
    if !outs.iter().any(|o| o.print == out.print && o.place == out.place) {
        outs.push(out.clone());
    }
}

fn new_out(cards: &crate::card_data::Cards, print: &str, place: OutPlace, kind: OutKind) -> Out {
    Out {
        print: print.to_string(),
        kind,
        supported: cards
            .of_print(print)
            .is_some_and(|card| matches!(cards::status(card), Status::Supported(_))),
        place,
        ability: None,
    }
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
pub(super) fn switching(card: &Card) -> bool {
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

/// Whether the card can take part in a way of some piece: an Energy card, a Pokémon, a
/// Trainer that switches, searches, attaches Energy or is Rare Candy, a Stadium, a card that
/// discards Tools.
fn has_a_way(card: &Card) -> bool {
    match card.kind {
        Kind::Energy | Kind::Pokemon => true,
        Kind::Trainer => {
            switching(card)
                || !deck_searches(card).is_empty()
                || attaches(card).is_some()
                || rare_candy(card)
                || card.is_stadium()
                || discards_tools(card)
        }
    }
}

/// Whether the card is a Trainer whose effect discards Pokémon Tools in play (Tool Scrapper).
fn discards_tools(card: &Card) -> bool {
    card.kind == Kind::Trainer
        && turn_scripts(card)
            .into_iter()
            .any(|script| facts::of_script(script).any(|f| f.discards_tools))
}

/// Whether the card is a Trainer whose effect evolves a Basic straight to a Stage 2 (Rare
/// Candy).
pub(super) fn rare_candy(card: &Card) -> bool {
    card.kind == Kind::Trainer
        && turn_scripts(card)
            .into_iter()
            .any(|script| facts::of_script(script).any(|f| f.evolves_skipping_stage_1))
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
