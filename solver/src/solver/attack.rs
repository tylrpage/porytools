//! The pieces' ways (tickets M6b 08 to 11, `docs/solver.md`, "Can attack goal (M6b)"): a Can
//! attack or In play goal turns into missing pieces (the Pokémon X in play, in the Active
//! Spot, the Energy it is short of for the attack, nothing stopping it), each with ways read
//! from the card files by DSL word (the effect facts, `facts.rs`), never by card name. A way a
//! fact of the turn rules out is pruned: it makes no out. The In play piece's ways make the
//! candidates for X (in play already, a Basic benched, an evolution, Rare Candy, each after a
//! search when its card is in the deck); a play that turns off what blocks a piece or an out
//! (a Stadium, Tool Scrapper, X switched out, the attachment that cures X) makes the candidate
//! again from after it.
//!
//! The lines are the one loop's (`rules.rs`, `rules/board.rs`, M6b 16 and 17): these rules give
//! only the outs and the piece with no way (`outs_and_no_way`), the draw groups' classes
//! (`tracked`) and the thin before a shuffle (`thinning_play`).
//!
//! Scope: Can attack, Energy attached and In play (of 1 Pokémon card or group) parts, alone, in
//! an `or`, or in an `and` with In hand parts (their cards in the hand kept, M6b 19).

use std::cell::Cell;

use crate::card_data::{Card, Kind};
use crate::cards::{self, CardEffect, Script, Status, Unit};
use crate::engine::continuous;
use crate::engine::{
    Choice, ChoiceKind, Command, Effect, Filter, Pause, Pick, Reason, Session, Type, skips_stage_1,
};
use crate::game::action::{ConditionKind, Zone};
use crate::game::queries::{energy_attached_this_turn, retreated_this_turn, supporter_played_this_turn};
use crate::game::{Id, Player, Print};

use super::facts;
use super::inert::{harmless_script, supporter_spent_or_playing};
use super::line::{NoWay, Piece};
use super::outs::{Out, OutKind, OutPlace, Outs, listed_outs};
use super::pieces::{Need, Needs};
use super::reach::scripts_of;
use super::rules::{Played, Step, known_deck, plain_draw, play_step};
use super::sure_outs::PiecesTracked;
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

/// A goal the pieces answer: a Can attack part, an Energy attached part, an In play part of 1,
/// or an `or` of them.
fn of_pieces(goal: &Goal) -> bool {
    match goal {
        Goal::CanAttack { .. } | Goal::EnergyAttached { .. } | Goal::InPlay { at_least: 1, .. } => true,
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
    /// X in play with `at_least` Energy of the type (or Energy cards) attached: the Energy
    /// piece (an Energy attached part, M6b 23).
    Energy {
        pokemon: &'g str,
        ty: Option<Type>,
        at_least: u32,
    },
}

impl Want<'_> {
    /// Whether the card (of this print) can be X, and what its Energy piece asks of it (an In
    /// play part: nothing, `Cost::Attack(0)` unread).
    fn fits(&self, card: &Card, print: &str) -> Option<Cost> {
        match self {
            Want::Attack { pokemon, attack } if card.name == *pokemon => card
                .attacks
                .iter()
                .position(|a| a.name == *attack)
                .map(|i| Cost::Attack(i as u8)),
            Want::Attack { .. } => None,
            Want::InPlay { group, .. } => (card.kind == Kind::Pokemon
                && (group.prints.iter().any(|p| p == print) || group.names.contains(&card.name)))
            .then_some(Cost::Attack(0)),
            Want::Energy {
                pokemon,
                ty,
                at_least,
            } => (card.kind == Kind::Pokemon && card.name == *pokemon).then_some(Cost::Units {
                ty: *ty,
                at_least: *at_least,
            }),
        }
    }

    fn place(&self) -> Place {
        match self {
            Want::Attack { .. } => Place::Active,
            Want::InPlay { place, .. } => *place,
            Want::Energy { .. } => Place::InPlay,
        }
    }

    fn attack(&self) -> Option<&str> {
        match self {
            Want::Attack { attack, .. } => Some(attack),
            Want::InPlay { .. } | Want::Energy { .. } => None,
        }
    }

    /// Whether the part has the Energy piece (Can attack, Energy attached).
    fn energy(&self) -> bool {
        !matches!(self, Want::InPlay { .. })
    }
}

/// What the Energy piece asks of X: the cost of its attack (by its position on X's top card),
/// or at least `at_least` units of Energy that count as `ty` (with none, Energy cards), as an
/// Energy attached part counts them (`Search::holds_part`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cost {
    Attack(u8),
    Units { ty: Option<Type>, at_least: u32 },
}

impl Default for Cost {
    fn default() -> Self {
        Cost::Attack(0)
    }
}

/// The type an Energy attached part names (`cards.json`'s name), none for Any.
pub(super) fn energy_type(energy: &Option<String>) -> Option<Type> {
    energy.as_deref().and_then(cards::type_named)
}

impl Cost {
    /// The units the player's Pokémon `x` (by its bottom card) is short of, with `more`
    /// attached too: `u32::MAX` when it isn't in play or has no such attack.
    pub(super) fn short(self, s: &Session, player: Player, x: Id, more: &[&Card]) -> u32 {
        let me = &s.state().players[player as usize];
        let Some(pk) = me.active.iter().chain(&me.bench).find(|pk| pk.stack[0] == x) else {
            return u32::MAX;
        };
        let Some(holder) = pk.stack.last().and_then(|&id| s.card(id)) else {
            return u32::MAX;
        };
        let attached: Vec<&Card> = pk
            .attached
            .iter()
            .filter_map(|&id| s.card(id))
            .chain(more.iter().copied())
            .collect();
        match self {
            Cost::Attack(position) => {
                let Some(cost) = continuous::attack_cost_of(s, player, x, position) else {
                    return u32::MAX;
                };
                let units: Vec<Unit> = attached
                    .iter()
                    .flat_map(|card| cards::energy_provided(card, holder))
                    .collect();
                shortage(&units, &cost)
            }
            Cost::Units { .. } => self.short_printed(holder, &attached),
        }
    }

    /// The units a card that can be X, out of play, would be short of with only `attached` on
    /// it: its printed cost for an attack.
    pub(super) fn short_printed(self, holder: &Card, attached: &[&Card]) -> u32 {
        match self {
            Cost::Attack(position) => {
                let Some(cost) = holder.attacks.get(position as usize).map(|a| &a.cost) else {
                    return u32::MAX;
                };
                let units: Vec<Unit> = attached
                    .iter()
                    .flat_map(|card| cards::energy_provided(card, holder))
                    .collect();
                shortage(&units, cost)
            }
            Cost::Units { ty, at_least } => {
                let counted = match ty {
                    // Energy cards, for Any.
                    None => attached.iter().filter(|c| c.kind == Kind::Energy).count(),
                    Some(ty) => attached
                        .iter()
                        .flat_map(|card| cards::energy_provided(card, holder))
                        .filter(|u| u.counts_for(ty.name()))
                        .count(),
                };
                at_least.saturating_sub(counted as u32)
            }
        }
    }
}

/// The goal's alternatives: each part of pieces.
fn alternatives(goal: &Goal) -> Vec<Want<'_>> {
    match goal {
        Goal::CanAttack { pokemon, attack } => vec![Want::Attack { pokemon, attack }],
        Goal::EnergyAttached {
            pokemon,
            energy,
            at_least,
        } => vec![Want::Energy {
            pokemon,
            ty: energy_type(energy),
            at_least: *at_least,
        }],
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

/// The pieces' outs and piece with no way.
pub(super) struct PieceAnswer {
    pub outs: Outs,
    pub no_way: Option<Box<NoWay>>,
    /// Some candidate is stopped (Asleep, Paralyzed, a lockout on the attack) and nothing in
    /// the hand clears it: a 0% answer is not answered yet rather than a claim of no way.
    pub stopped: bool,
}

/// The pieces' outs and piece with no way from `s`, the goal not holding there.
pub(super) fn outs_and_no_way<'c>(search: &Search<'c>, s: &Session<'c>) -> Result<PieceAnswer, SolveError> {
    answer_with(search, s)
}

/// The cards the In play pieces' ways left read at `s`, for a draw's groups (`Rules::tracked`),
/// with no In hand cards kept.
pub(super) fn tracked(search: &Search, s: &Session) -> PiecesTracked {
    rules_for(search, Vec::new()).tracked(s)
}

/// The play before a shuffle that thins the deck (`Rules::thin`'s next play), none past it.
pub(super) fn thinning_play(search: &Search, s: &Session, supporter: Option<Id>) -> Option<Command> {
    let rules = rules_for(search, Vec::new());
    if rules.reads_sizes(s) {
        return None;
    }
    rules.next_thin(s, supporter.unwrap_or(Id::MAX), &[])
}

fn rules_for<'r, 'c>(search: &'r Search<'c>, keep: Vec<Id>) -> Rules<'r, 'c> {
    Rules {
        search,
        player: search.player,
        keep,
        positions: Cell::new(0),
    }
}

fn answer_with<'c>(search: &Search<'c>, s: &Session<'c>) -> Result<PieceAnswer, SolveError> {
    let player = search.player;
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
    // An `and`'s In hand parts: as many of their cards in the hand as each counts kept; a
    // part not met yet adds its own outs (its cards, the searches that find them), since the
    // getting rules find its missing cards like any card a way needs.
    let mut keep = Vec::new();
    let mut in_hand_outs: Vec<Out> = Vec::new();
    if let Goal::And { parts } = search.goal {
        let state = s.state();
        for part in parts {
            if let Goal::InHand {
                cards: group,
                at_least,
            } = part
            {
                let kept: Vec<Id> = state.players[player as usize]
                    .hand
                    .iter()
                    .copied()
                    .filter(|id| search.in_group(group, state, *id) && !keep.contains(id))
                    .take(*at_least as usize)
                    .collect();
                keep.extend(kept);
                if !search.holds_part(part, s) {
                    let decklist = s.record().start.players[player as usize].deck.contents.as_ref();
                    let needs = Needs::Cards(vec![Need {
                        cards: group,
                        count: *at_least,
                    }]);
                    in_hand_outs.extend(
                        listed_outs(
                            search.cards,
                            &needs,
                            state,
                            player,
                            decklist,
                            search.speed_ups.ability_copies,
                        )
                        .outs,
                    );
                }
            }
        }
    }
    let rules = rules_for(search, keep);
    let mut outs: Vec<Out> = Vec::new();
    for out in in_hand_outs {
        if !outs.iter().any(|o| o.print == out.print && o.place == out.place) {
            outs.push(out);
        }
    }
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
        if alt.way {
            any_way = true;
        } else {
            no_way = no_way.or(alt.no_way);
        }
    }
    let order = |place: OutPlace| match place {
        OutPlace::Deck => 0,
        OutPlace::Hand => 1,
        OutPlace::Play => 2,
    };
    let decklist = rules.decklist(s);
    let position = |print: &Print| decklist.iter().position(|p| p == print).unwrap_or(usize::MAX);
    outs.sort_by_key(|o| (order(o.place), o.kind, position(&o.print)));
    Ok(PieceAnswer {
        outs: Outs { outs },
        no_way: if any_way { None } else { no_way.map(Box::new) },
        stopped,
    })
}

struct Rules<'r, 'c> {
    search: &'r Search<'c>,
    player: Player,
    /// The cards of an `and`'s In hand parts: never discarded.
    keep: Vec<Id>,
    positions: Cell<u64>,
}

/// One alternative's answer.
struct Alternative {
    /// Some candidate has a way left for every piece, or a draw may still find one.
    way: bool,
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
    /// What its Energy piece asks of it.
    cost: Cost,
    /// A play that turned something off made it (M6b 11): its pieces with no way left name
    /// none, since the candidate it came from is named.
    variant: bool,
    /// The card of that play, an out when the candidate has a line.
    off: Option<Print>,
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

/// What a plan's choices are answered by.
#[derive(Clone, Default)]
struct Ctx {
    x: Id,
    cost: Cost,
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
                .any(|v| !self.pieces(&v.at, v.x, v.cost, want).stopped)
            {
                cleared.push(i);
            }
            variants.extend(more);
        }
        let base = candidates.len();
        candidates.extend(variants);
        let mut alt = Alternative {
            way: false,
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
        for (i, c) in candidates.iter().enumerate() {
            let pieces = self.pieces(&c.at, c.x, c.cost, want);
            if pieces.stopped {
                if i < base && !cleared.contains(&i) {
                    // Nothing in the hand clears it: a draw may still find a way's card.
                    alt.stopped = true;
                    alt.way |= self.off_cards_in_deck(s);
                }
                continue;
            }
            let turn = self.turn(&c.at);
            let ways = self.ways(&c.at, &pieces, &turn, c.x, c.cost);
            if let Some(piece) = ways.no_way.clone() {
                if c.variant || self.stadium_in_deck_may_help(s) {
                    // The candidate it came from is named, or has a way of its own; or a
                    // Stadium a draw may find would replace the one in play.
                    alt.way = true;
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
            alt.way = true;
        }
        // The In play piece's outs for each print no candidate puts into play (it needs a
        // draw first), or that a candidate with no dead piece puts into play.
        for (put, outs) in &in_play_outs {
            let built = candidates.iter().any(|c| c.put.as_ref() == Some(put));
            if !built || alive.contains(&put) {
                alt.way |= !built;
                for out in outs {
                    add_out(&mut alt.outs, out);
                }
            }
        }
        Ok(alt)
    }

    /// The Pokémon the part names, for the answer's piece with no way: a Can attack part's,
    /// an In play part's first card's.
    fn pokemon_name(&self, want: Want) -> String {
        match want {
            Want::Attack { pokemon, .. } | Want::Energy { pokemon, .. } => pokemon.to_string(),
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
            if let Some(cost) = want.fits(top, print).filter(|_| fits_place(active)) {
                out.push(Candidate {
                    at: s.clone(),
                    prefix: Vec::new(),
                    put: None,
                    searched: false,
                    x: pk.stack[0],
                    cost,
                    variant: false,
                    off: None,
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
            let Some(cost) = want.fits(card, print) else {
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
                if let Some(c) = self.put_into_play(s, print, cost, bottom, &steps)? {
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
        cost: Cost,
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
            cost,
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
            cost,
            variant: false,
            off: None,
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

    fn pieces(&self, s: &Session, x: Id, cost: Cost, want: Want) -> Pieces {
        let me = &s.state().players[self.player as usize];
        let active = me.active.as_ref().filter(|pk| pk.stack[0] == x);
        if !want.energy() {
            // An In play part: X Active only for the Active Spot.
            return Pieces {
                active: active.is_some() || want.place() != Place::Active,
                short: 0,
                stopped: false,
                condition: false,
            };
        }
        let Some(attack) = want.attack() else {
            // An Energy attached part: the Energy piece alone.
            return Pieces {
                active: true,
                short: self.short(s, x, cost, &[]),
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
            short: self.short(s, x, cost, &[]),
            stopped: condition || s.lockouts(self.player).attack_locked(x, attack),
            condition,
        }
    }

    /// The units of Energy X is short of for the Energy piece, with `more` attached too.
    fn short(&self, s: &Session, x: Id, cost: Cost, more: &[&Card]) -> u32 {
        cost.short(s, self.player, x, more)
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
    fn ways(&self, s: &Session, pieces: &Pieces, turn: &Turn, x: Id, cost: Cost) -> Ways {
        let cards = self.search.cards;
        let available = self.available(s);
        let card_of = |print: &str| cards.of_print(print);
        let in_deck = |print: &str| {
            available
                .iter()
                .any(|(p, at)| p == print && *at == OutPlace::Deck)
        };
        let x_top = self.units_on(s, x).map(|(holder, _)| holder);

        // Energy: what one manual attachment can fill, and whether acceleration can.
        let fills = |card: &Card| pieces.short.saturating_sub(self.short(s, x, cost, &[card]));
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
            return Ways { no_way, outs };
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
        Ways { no_way: None, outs }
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

    /// A copy of the print in the player's hand.
    fn in_hand(&self, s: &Session, print: &str) -> Option<Id> {
        let state = s.state();
        state.players[self.player as usize]
            .hand
            .iter()
            .copied()
            .find(|&id| state.print_of(id) == Some(print))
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
                                && self.short(s, ctx.x, ctx.cost, &[card])
                                    < self.short(s, ctx.x, ctx.cost, &[])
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
        let before = self.pieces(s, c.x, c.cost, want);
        let legal = s.legal_commands();
        let allowed = |command: &Command| legal.iter().any(|(c, v)| c == command && v.is_ok());
        let ctx = Ctx {
            x: c.x,
            cost: c.cost,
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
            self.pieces(at, c.x, c.cost, want).condition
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
                let after = self.pieces(&at, c.x, c.cost, want);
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
                        cost: c.cost,
                        variant: true,
                        off: off.clone(),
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

/// The draw groups' classes and the thin before a shuffle (ticket M6b 10, `docs/solver.md`,
/// "Can attack goal (M6b)", "Draws on pieces"): the cards the ways left read, for the one
/// loop's draws (`rules.rs`, `Rules::groups_for`).
impl<'c> Rules<'_, 'c> {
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
            let fitting: Vec<(&Print, &Card, Cost)> = decklist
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
            let xs: Vec<(Id, Cost, bool)> = in_play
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
            let mut all_short = want.energy();
            let mut fills: Vec<&Print> = Vec::new();
            if want.energy() {
                for &(x, cost, _) in &xs {
                    let short = self.short(s, x, cost, &[]);
                    short_any |= short > 0;
                    all_short &= short > 0;
                    for (print, card) in &decklist {
                        if card.kind == Kind::Energy && short > 0 && self.short(s, x, cost, &[card]) < short {
                            fills.push(print);
                        }
                    }
                }
                for (print, card, cost) in &fitting {
                    let left = in_hand(print) || deck.iter().any(|(q, n)| q == *print && *n > 0);
                    let short = cost.short_printed(card, &[]);
                    if !left || short == u32::MAX {
                        continue;
                    }
                    short_any |= short > 0;
                    all_short = false;
                    for (print, energy) in &decklist {
                        if energy.kind == Kind::Energy
                            && short > 0
                            && cost.short_printed(card, &[energy]) < short
                        {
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
                    .any(|&(x, cost, _)| self.pieces(s, x, cost, want).stopped);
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
}

/// The script of the card's activated Ability when it is a plain draw (Lunar Cycle).
pub(super) fn plain_draw_ability(card: &Card) -> Option<&'static Script> {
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
pub(super) fn deck_searches(card: &Card) -> Vec<&'static Filter> {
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
pub(super) fn has_a_way(card: &Card) -> bool {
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
pub(super) fn discards_tools(card: &Card) -> bool {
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
pub(super) fn attaches(card: &Card) -> Option<&'static Filter> {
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
pub(super) fn shortage(units: &[Unit], cost: &[String]) -> u32 {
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
}
