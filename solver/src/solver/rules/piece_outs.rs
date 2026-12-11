//! The pieces' outs, their piece with no way, the draw groups' classes and the thin before a
//! shuffle, all read from the one loop's ways (ticket M6b 25, `docs/solver.md`, "Outs and no
//! way from the ways"; [ADR 0005](../../../../docs/adr/0005-outs-are-ways-with-requirements.md):
//! outs are ways with requirements). Each wanted Pokémon of the board (`board.rs`, `Wanted`:
//! its way's put, move, the Energy piece) is read at the position: a requirement with a card left that meets it (in the
//! deck as the player knows it, or in the hand and not kept for an In hand part) makes outs (the
//! card, the searches that find it in the deck; a card in the discard pile that a recovery left
//! takes back, the recovery: ticket M6b 28); a piece whose ways left have no such card, or
//! that a fact of the turn rules out, is the way's piece with no way. When every way has one,
//! the answer is 0% at once and names the piece.

use crate::card_data::{Card, Kind};
use crate::cards::{self, Status};
use crate::engine::continuous;
use crate::engine::{Command, Reason, Session, skips_stage_1};
use crate::game::queries::{energy_attached_this_turn, retreated_this_turn, supporter_played_this_turn};
use crate::game::{Id, Print};

use super::super::inert::supporter_spent_or_playing;
use super::super::line::{NoWay, Piece};
use super::super::outs::{Out, OutKind, OutPlace, Outs, listed_outs};
use super::super::pieces::{Need, Needs};
use super::super::sure_outs::PiecesTracked;
use super::super::{CardGroup, Goal, Place, SolveError};
use super::board::{InPlay, Move, Put, Wanted, spot_taken};
use super::way_facts::{
    Cost, attaches, deck_searches, decklist_energy, discard_searches, discards_tools, makes_bench_room,
    rare_candy, switching,
};
use super::{Rules, command_card, known_deck};

/// The pieces' outs and piece with no way.
pub(super) struct PieceAnswer {
    pub outs: Outs,
    /// The pieces to name when the goal has no way left: one with no way by itself, or the
    /// several that compete when each has a way alone and together none.
    pub no_way: Vec<NoWay>,
    /// Something stops X (Asleep, Paralyzed, a lockout on the attack) and nothing in the hand
    /// clears it: a 0% answer is not answered yet rather than a claim of no way.
    pub stopped: bool,
}

/// A goal part: a wanted Pokémon's, or the Stadium in play.
#[derive(Clone, Copy)]
enum Part<'w> {
    Wanted(&'w Wanted),
    /// Its group and its goal part's index.
    Stadium(&'w CardGroup, u32),
}

impl Part<'_> {
    fn same(&self, other: &Part) -> bool {
        match (self, other) {
            (Part::Wanted(a), Part::Wanted(b)) => same_part(a, b),
            (Part::Stadium(a, i), Part::Stadium(b, j)) => a == b && i == j,
            _ => false,
        }
    }
}

/// A goal part's ways over the alternatives.
struct PartWays<'w> {
    part: Part<'w>,
    /// An alternative with the part has a way.
    has_way: bool,
    /// The part's own way has a way in some alternative, whatever the others' do.
    alone: bool,
    /// The piece the way that got furthest has none for.
    piece: Option<Piece>,
}

/// What one way gives at the position.
enum Verdict {
    /// Every piece has a way left.
    Way,
    /// The first piece with no way left: In play, then Active, then Energy.
    NoWay(Piece),
    /// X is stopped and nothing in the hand clears it: no claim either way.
    Stopped,
}

/// The X an Energy piece is read on: one in play, or a card that can be X with what it would
/// keep from the Pokémon it evolves.
enum Target<'s> {
    InPlay(Id, Cost),
    Coming(&'s Card, Vec<&'s Card>, Cost),
}

impl<'c> Rules<'_, 'c> {
    /// The pieces' outs and piece with no way from `s`, the goal not holding there.
    pub(super) fn piece_answer(&self, s: &Session) -> Result<PieceAnswer, SolveError> {
        let Some(board) = self.board.as_ref() else {
            return Err(SolveError::NotAnsweredYet);
        };
        let cards = self.search.cards;
        // An In play part counts Pokémon only (a Stadium is not answered yet).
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
        if board
            .alternatives
            .iter()
            .flat_map(|a| &a.wanted)
            .any(|w| !pokemon_only(&w.x))
        {
            return Err(SolveError::NotAnsweredYet);
        }
        let player = self.search.player;
        let state = s.state();
        // An `and`'s In hand parts: as many of their cards in the hand as each counts are kept,
        // and serve no way; a part not met yet adds its own outs (its cards, the searches that
        // find them).
        let mut keep: Vec<Id> = Vec::new();
        let mut outs: Vec<Out> = Vec::new();
        if let Goal::And { parts } = self.search.goal {
            for part in parts {
                let Goal::InHand {
                    cards: group,
                    at_least,
                } = part
                else {
                    continue;
                };
                let kept: Vec<Id> = state.players[player as usize]
                    .hand
                    .iter()
                    .copied()
                    .filter(|id| self.search.in_group(group, state, *id) && !keep.contains(id))
                    .take(*at_least as usize)
                    .collect();
                keep.extend(kept);
                if !self.search.holds_part(part, s) {
                    let decklist = s.record().start.players[player as usize].deck.contents.as_ref();
                    let needs = Needs::Cards(vec![Need {
                        cards: group,
                        count: *at_least,
                    }]);
                    for out in listed_outs(
                        cards,
                        &needs,
                        state,
                        player,
                        decklist,
                        self.search.speed_ups.ability_copies,
                    )
                    .outs
                    {
                        add_out(&mut outs, out);
                    }
                }
            }
        }
        let available = self.available(s, &keep);
        // Each goal part's ways, in the goal's order: whether one has a way, whether one has a
        // way by itself, and the piece the way that got furthest has none for. An alternative
        // has a way when each of its wanted Pokémon has one and they don't compete for what the
        // turn can give (`competing`). Its outs are theirs, also when they compete: each piece
        // alone still has its way, and the page lists what it would use beside the line that
        // names the pieces.
        let mut parts: Vec<PartWays> = Vec::new();
        let mut together: Option<Vec<NoWay>> = None;
        let mut stopped = false;
        for alternative in board
            .alternatives
            .iter()
            .filter(|a| !a.wanted.is_empty() || a.stadium.is_some())
        {
            let mut has_way = true;
            let mut of_parts: Vec<usize> = Vec::new();
            // The parts this alternative has no way for (an In play part of N: any of its copies).
            let mut failed: Vec<usize> = Vec::new();
            let mut found_all: Vec<Out> = Vec::new();
            let stadium = alternative
                .stadium
                .map(|group| Part::Stadium(group, alternative.stadium_part));
            for part in stadium
                .into_iter()
                .chain(alternative.wanted.iter().map(Part::Wanted))
            {
                let (verdict, found) = match part {
                    Part::Wanted(way) => self.way_answer(s, way, &available),
                    Part::Stadium(group, _) => self.stadium_answer(s, group),
                };
                let i = match parts.iter().position(|p| p.part.same(&part)) {
                    Some(i) => i,
                    None => {
                        parts.push(PartWays {
                            part,
                            has_way: false,
                            alone: false,
                            piece: None,
                        });
                        parts.len() - 1
                    }
                };
                of_parts.push(i);
                match verdict {
                    Verdict::Way => found_all.extend(found),
                    Verdict::Stopped => stopped = true,
                    Verdict::NoWay(piece) => {
                        has_way = false;
                        failed.push(i);
                        if parts[i].piece.as_ref().is_none_or(|old| rank(&piece) > rank(old)) {
                            parts[i].piece = Some(piece);
                        }
                    }
                }
            }
            for &i in &of_parts {
                if !failed.contains(&i) {
                    parts[i].alone = true;
                }
            }
            if has_way {
                for out in std::mem::take(&mut found_all) {
                    add_out(&mut outs, out);
                }
                let competing = self.competing(s, &alternative.wanted);
                if !competing.is_empty() {
                    has_way = false;
                    together.get_or_insert_with(|| {
                        // An In play part of N's copies are its one piece.
                        let mut named: Vec<NoWay> = Vec::new();
                        for (way, piece) in competing {
                            let no_way = self.named(s, way, piece);
                            if !named.contains(&no_way) {
                                named.push(no_way);
                            }
                        }
                        named
                    });
                }
            }
            if has_way {
                for i in of_parts {
                    parts[i].has_way = true;
                }
            }
        }
        // No way left: a piece with no way by itself is named; else the pieces that compete.
        let named = |part: &PartWays| {
            let piece = part.piece.clone()?;
            Some(match part.part {
                Part::Wanted(way) => self.named(s, way, piece),
                Part::Stadium(group, i) => NoWay {
                    name: super::group_name(self.search, group),
                    part: i,
                    piece,
                },
            })
        };
        let no_way: Vec<NoWay> = if parts.iter().any(|p| p.has_way) {
            Vec::new()
        } else if let Some(together) = together {
            // One named (an In play part of N short of Bench places) has no way itself.
            match parts.iter().find(|p| !p.alone && p.piece.is_some()) {
                Some(lone) => named(lone).into_iter().collect(),
                None => together,
            }
        } else {
            parts.iter().find_map(named).into_iter().collect()
        };
        let order = |place: OutPlace| match place {
            OutPlace::Deck => 0,
            OutPlace::Hand => 1,
            OutPlace::Play => 2,
        };
        let decklist = self.decklist_prints(s);
        let position = |print: &Print| decklist.iter().position(|p| p == print).unwrap_or(usize::MAX);
        outs.sort_by_key(|o| (order(o.place), o.kind, position(&o.print)));
        Ok(PieceAnswer {
            outs: Outs { outs },
            no_way,
            stopped,
        })
    }

    /// The Stadium piece's verdict at `s` and, with a way left, its outs (`docs/solver.md`, "A
    /// Stadium in play"): met when one of the group is in play, whoever played it; no way once
    /// the turn's Stadium play is made, or with no copy left that can come to the hand (the In
    /// hand part's ceiling of 0); else the outs of a card of the group in the hand.
    fn stadium_answer(&self, s: &Session, group: &CardGroup) -> (Verdict, Vec<Out>) {
        if self.stadium_met(s, group) {
            return (Verdict::Way, Vec::new());
        }
        let no_way = Verdict::NoWay(Piece::InPlay {
            count: 1,
            more: false,
        });
        if self.stadium_dead(s, group) {
            return (no_way, Vec::new());
        }
        let player = self.search.player;
        let in_hand = Goal::InHand {
            cards: group.clone(),
            at_least: 1,
        };
        let mine = matches!(s.pause(), crate::engine::Pause::Commands(p) if *p == player);
        if self.search.ceiling_for(&in_hand, s, !mine) == Some(0.0) {
            return (no_way, Vec::new());
        }
        let state = s.state();
        let decklist = s.record().start.players[player as usize].deck.contents.as_ref();
        let needs = Needs::Cards(vec![Need {
            cards: group,
            count: 1,
        }]);
        let outs = listed_outs(
            self.search.cards,
            &needs,
            state,
            player,
            decklist,
            self.search.speed_ups.ability_copies,
        )
        .outs;
        (Verdict::Way, outs)
    }

    /// The way's verdict at `s` and, with a way left, its outs: the cards that meet a
    /// requirement of a piece not met yet and the searches that find them in the deck.
    fn way_answer(
        &self,
        s: &Session,
        way: &Wanted,
        available: &[(Print, Option<OutPlace>)],
    ) -> (Verdict, Vec<Out>) {
        if spot_taken(way) {
            return (Verdict::NoWay(Piece::Active), Vec::new());
        }
        let cards = self.search.cards;
        let state = s.state();
        let player = self.search.player;
        // An In play part of more than the place holds.
        if way.copy >= way.room(crate::game::queries::bench_limit(state, player)) {
            return (
                Verdict::NoWay(Piece::InPlay {
                    count: way.count,
                    more: false,
                }),
                Vec::new(),
            );
        }
        let supporter_played = supporter_played_this_turn(state, cards, player);
        let usable = |card: &Card| !card.is_supporter() || !supporter_played;
        let mut outs: Vec<Out> = Vec::new();
        // A card in the discard pile (`None`) isn't an out itself: the recoveries that take it
        // back are (`recoveries_for`).
        let out = |outs: &mut Vec<Out>, print: &str, place: Option<OutPlace>, kind: OutKind| {
            if let Some(place) = place {
                add_out(outs, new_out(cards, print, place, kind));
            }
        };
        // The searches for one of `wanted` (cards with a copy in the deck).
        let searches_for = |outs: &mut Vec<Out>, wanted: &[&Card]| {
            if wanted.is_empty() {
                return;
            }
            for (print, place) in available {
                let finds = cards.of_print(print).is_some_and(|card| {
                    usable(card)
                        && deck_searches(card)
                            .iter()
                            .any(|f| wanted.iter().any(|w| f.passes(w)))
                });
                if finds {
                    out(outs, print, *place, OutKind::Search);
                }
            }
        };
        // The recoveries for one of `wanted` (cards in the discard pile).
        let recoveries_for = |outs: &mut Vec<Out>, wanted: &[&Card]| {
            for (print, place) in available {
                let finds = cards.of_print(print).is_some_and(|card| {
                    usable(card)
                        && discard_searches(card)
                            .iter()
                            .any(|f| wanted.iter().any(|w| f.passes(w)))
                });
                if finds {
                    out(outs, print, *place, OutKind::Recovery);
                }
            }
        };
        let in_play = self.in_play(s);

        // The In play piece: X from the hand or the deck, benched or evolving a Pokémon in play
        // that can evolve now, or Rare Candy (one left) onto a Basic.
        let mut coming: Vec<(&Card, Vec<&Card>)> = Vec::new();
        let benchable = self.basic_benchable(s);
        if self.x_placed(s, way).is_none() {
            let candies: Vec<&(Print, Option<OutPlace>)> = match way.put {
                Put::Candy => available
                    .iter()
                    .filter(|(p, _)| cards.of_print(p).is_some_and(|c| usable(c) && rare_candy(c)))
                    .collect(),
                Put::Plain => Vec::new(),
            };
            let mut in_deck: Vec<&Card> = Vec::new();
            let mut in_discard: Vec<&Card> = Vec::new();
            for (print, place) in available {
                let Some(card) = cards.of_print(print).filter(|c| self.is_x(way, print, c)) else {
                    continue;
                };
                let onto: Vec<&InPlay> = in_play
                    .iter()
                    .filter(|pk| Self::place_allows(way, pk.active) && s.can_evolve_now(pk.bottom))
                    .filter(|pk| match way.put {
                        Put::Plain => card.evolves_from.as_deref() == Some(pk.top.name.as_str()),
                        Put::Candy => {
                            !candies.is_empty()
                                && pk.top.is_basic_pokemon()
                                && skips_stage_1(cards, card, &pk.top.name)
                        }
                    })
                    .collect();
                let benched =
                    way.put == Put::Plain && way.moved != Move::Stay && card.is_basic_pokemon() && benchable;
                if onto.is_empty() && !benched {
                    continue;
                }
                if benched {
                    coming.push((card, Vec::new()));
                }
                for pk in onto {
                    coming.push((card, self.attached(s, pk.bottom)));
                }
                out(&mut outs, print, *place, OutKind::Named);
                match place {
                    Some(OutPlace::Deck) => in_deck.push(card),
                    None => in_discard.push(card),
                    _ => {}
                }
            }
            // A Bench part's X Active: a switch can move it to the Bench (no claim).
            if coming.is_empty()
                && way.place == Place::Bench
                && in_play
                    .iter()
                    .any(|pk| pk.active && self.is_x(way, pk.top_print, pk.top))
            {
                return (Verdict::Way, outs);
            }
            if coming.is_empty() {
                // X in play but not where the way wants it: the Active piece is the one missing.
                let x_in_play = in_play.iter().any(|pk| self.is_x(way, pk.top_print, pk.top));
                let piece = if way.place == Place::Active && x_in_play {
                    Piece::Active
                } else {
                    Piece::InPlay {
                        count: way.count,
                        more: false,
                    }
                };
                return (Verdict::NoWay(piece), Vec::new());
            }
            for &(print, place) in &candies {
                out(&mut outs, print, *place, OutKind::Named);
                if let Some(card) = cards.of_print(print) {
                    match place {
                        Some(OutPlace::Deck) => in_deck.push(card),
                        None => in_discard.push(card),
                        _ => {}
                    }
                }
            }
            searches_for(&mut outs, &in_deck);
            recoveries_for(&mut outs, &in_discard);
        }

        // Nothing stops it: X stopped in the Active Spot needs a play from the hand that clears
        // it (a turning-off play, a switching card, the retreat).
        let off: Vec<Command> = if way.can_attack() {
            self.off_plays(s, way)
        } else {
            Vec::new()
        };
        if way.can_attack() && self.x_stopped_active(s, way) {
            let hand = &state.players[player as usize].hand;
            let switch_in_hand = hand
                .iter()
                .any(|&id| s.card(id).is_some_and(|c| usable(c) && switching(c)));
            if off.is_empty() && !switch_in_hand && self.retreat_short(s) != Some(0) {
                return (Verdict::Stopped, Vec::new());
            }
        }
        for command in &off {
            if let Some(print) = command_card(command).and_then(|id| state.print_of(id)) {
                out(&mut outs, print, Some(OutPlace::Hand), OutKind::Named);
            }
        }

        // The Energy piece: what one manual attachment of an Energy card left can fill, and
        // whether the decklist accelerates.
        let accelerates = self.accelerates(s);
        let attach_unused = !energy_attached_this_turn(state, player);
        let energy: Vec<(&Print, Option<OutPlace>, &Card)> = available
            .iter()
            .filter_map(|(p, place)| Some((p, *place, cards.of_print(p).filter(|c| c.kind == Kind::Energy)?)))
            .collect();
        let target = if way.has_energy() {
            self.energy_target(s, way, &coming)
        } else {
            None
        };
        let short = target.as_ref().map_or(0, |t| self.short_on(s, t, &[]));
        let short = if short == u32::MAX { 0 } else { short };
        let fills = |card: &Card| -> u32 {
            target
                .as_ref()
                .map_or(0, |t| short.saturating_sub(self.short_on(s, t, &[card])))
        };
        let manual_most = if attach_unused {
            energy.iter().map(|(_, _, c)| fills(c)).max().unwrap_or(0)
        } else {
            0
        };
        // Another Stadium may lower an attack's cost (Nighttime Mine replaced): one in the deck
        // unless the goal wants the one in play, a turning-off play, or the goal's Stadium not
        // played yet (its piece has its own way).
        let goals_unplayed =
            !state.stadium.is_empty() && self.stadium_part(way).is_some_and(|g| !self.stadium_met(s, g));
        let stadium_may = way.can_attack()
            && ((self.stadium_in_deck_may_help(s) && !self.keeps_stadium(s, way))
                || !off.is_empty()
                || goals_unplayed);
        let energy_dead = short > manual_most && !accelerates && !stadium_may;

        // The Active piece: a switching card left, or the retreat (paid by what is attached, by
        // acceleration, or by the turn's attachment when the Energy piece doesn't need it).
        let mut active_dead = false;
        let mut switches: Vec<(&Print, Option<OutPlace>)> = Vec::new();
        if way.place == Place::Active && !self.x_active(s, way) {
            match way.moved {
                Move::Switch => {
                    switches = available
                        .iter()
                        .filter(|(p, _)| cards.of_print(p).is_some_and(|c| usable(c) && switching(c)))
                        .map(|(p, place)| (p, *place))
                        .collect();
                    active_dead = switches.is_empty();
                }
                Move::Retreat => {
                    let holder = state.players[player as usize]
                        .active
                        .as_ref()
                        .and_then(|pk| s.card(*pk.stack.last()?));
                    let one_card = holder.map_or(0, |holder| {
                        energy
                            .iter()
                            .map(|(_, _, c)| cards::energy_provided(c, holder).len() as u32)
                            .max()
                            .unwrap_or(0)
                    });
                    let energy_needs_attach = short > 0 && !accelerates;
                    active_dead = match self.retreat_short(s) {
                        None => true,
                        Some(0) => false,
                        Some(need) => {
                            !(accelerates || (attach_unused && !energy_needs_attach && need <= one_card))
                        }
                    };
                }
                Move::Stay | Move::None => {}
            }
        }
        if active_dead {
            return (Verdict::NoWay(Piece::Active), Vec::new());
        }
        if energy_dead {
            return (Verdict::NoWay(Piece::Energy { units: short }), Vec::new());
        }

        let mut in_deck: Vec<&Card> = Vec::new();
        let mut in_discard: Vec<&Card> = Vec::new();
        for (print, place) in &switches {
            out(&mut outs, print, *place, OutKind::Named);
            if let Some(card) = cards.of_print(print) {
                match place {
                    Some(OutPlace::Deck) => in_deck.push(card),
                    None => in_discard.push(card),
                    _ => {}
                }
            }
        }
        if short > 0 {
            if attach_unused {
                for (print, place, card) in &energy {
                    if fills(card) > 0 {
                        out(&mut outs, print, *place, OutKind::Named);
                        match place {
                            Some(OutPlace::Deck) => in_deck.push(card),
                            None => in_discard.push(card),
                            _ => {}
                        }
                    }
                }
            }
            if accelerates && let Some(top) = target.as_ref().and_then(|t| self.target_top(s, t)) {
                for (print, place) in available {
                    let fits = cards.of_print(print).is_some_and(|card| {
                        usable(card) && attaches(card).is_some_and(|onto| onto.passes(top))
                    });
                    if fits {
                        out(&mut outs, print, *place, OutKind::Named);
                    }
                }
            }
        }
        searches_for(&mut outs, &in_deck);
        recoveries_for(&mut outs, &in_discard);
        (Verdict::Way, outs)
    }

    /// The X the way's Energy piece is read on: X in play (`Rules::target_x`), else the card
    /// coming into play short of the fewest units.
    fn energy_target<'s>(
        &self,
        s: &'s Session,
        way: &Wanted,
        coming: &[(&'s Card, Vec<&'s Card>)],
    ) -> Option<Target<'s>> {
        if let Some((x, cost)) = self.target_x(s, way) {
            return Some(Target::InPlay(x, cost));
        }
        coming
            .iter()
            .filter_map(|(card, attached)| {
                if !way.has_energy() {
                    return None;
                }
                Some(Target::Coming(card, attached.clone(), Self::cost_of(way, card)?))
            })
            .min_by_key(|t| self.short_on(s, t, &[]))
    }

    /// The units the target is short of, with `more` attached too.
    fn short_on(&self, s: &Session, target: &Target, more: &[&Card]) -> u32 {
        match target {
            Target::InPlay(x, cost) => self.short(s, *x, cost, more),
            Target::Coming(card, attached, cost) => {
                let all: Vec<&Card> = attached.iter().chain(more).copied().collect();
                cost.short_printed(card, &all, &decklist_energy(s, self.search.player))
            }
        }
    }

    /// The target's card: X's top card in play, or the card coming into play.
    fn target_top<'s>(&self, s: &'s Session, target: &Target<'s>) -> Option<&'s Card> {
        match target {
            Target::InPlay(x, _) => self
                .in_play(s)
                .into_iter()
                .find(|pk| pk.bottom == *x)
                .map(|pk| pk.top),
            Target::Coming(card, _, _) => Some(card),
        }
    }

    /// The cards attached to the player's Pokémon `bottom`.
    fn attached<'s>(&self, s: &'s Session, bottom: Id) -> Vec<&'s Card> {
        let me = &s.state().players[self.search.player as usize];
        me.active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack[0] == bottom)
            .map(|pk| pk.attached.iter().filter_map(|&id| s.card(id)).collect())
            .unwrap_or_default()
    }

    /// The prints with a copy the player could still use this turn: the deck as they know it,
    /// and the hand less the cards kept for an In hand part.
    fn available(&self, s: &Session, keep: &[Id]) -> Vec<(Print, Option<OutPlace>)> {
        let state = s.state();
        let player = self.search.player;
        let me = &state.players[player as usize];
        let mut out: Vec<(Print, Option<OutPlace>)> = Vec::new();
        let mut add = |print: &str, place: Option<OutPlace>| {
            if !out.iter().any(|(p, at)| p == print && *at == place) {
                out.push((print.to_string(), place));
            }
        };
        for (print, n) in known_deck(s, player) {
            if n > 0 {
                add(&print, Some(OutPlace::Deck));
            }
        }
        for &id in me.deck.top.iter().chain(&me.deck.bottom) {
            if let Some(print) = state.print_of(id) {
                add(print, Some(OutPlace::Deck));
            }
        }
        for &id in me.hand.iter().filter(|id| !keep.contains(id)) {
            if let Some(print) = state.print_of(id) {
                add(print, Some(OutPlace::Hand));
            }
        }
        // A card in the discard pile that a recovery in the deck or the hand takes back (the
        // discard pile is public: it is there or not).
        let recoveries: Vec<&Card> = out
            .iter()
            .filter_map(|(print, _)| self.search.cards.of_print(print))
            .filter(|card| !discard_searches(card).is_empty())
            .collect();
        let mut discarded: Vec<(Print, Option<OutPlace>)> = Vec::new();
        for &id in &me.discard {
            let (Some(print), Some(card)) = (state.print_of(id), s.card(id)) else {
                continue;
            };
            let taken = recoveries
                .iter()
                .any(|r| discard_searches(r).iter().any(|f| f.passes(card)));
            if taken && !discarded.iter().any(|(p, _)| p == print) {
                discarded.push((print.to_string(), None));
            }
        }
        out.extend(discarded);
        out
    }

    /// The prints of the player's decklist, in its order.
    pub(super) fn decklist_prints(&self, s: &Session) -> Vec<Print> {
        s.record().start.players[self.search.player as usize]
            .deck
            .contents
            .iter()
            .flatten()
            .map(|(p, _)| p.clone())
            .collect()
    }

    /// The way's piece with no way, named: the Pokémon its part names (a Can attack or Energy
    /// attached part's, an In play part's cards, "Riolu or Solrock") and the part. An In play
    /// piece of a part of more than 1 counts how many are missing (M6b 45, `Piece::InPlay`).
    fn named(&self, s: &Session, way: &Wanted, piece: Piece) -> NoWay {
        let piece = match piece {
            Piece::InPlay { count, .. } if count > 1 => {
                let counted = self.counted(s, way);
                if counted > 0 && counted < count {
                    Piece::InPlay {
                        count: count - counted,
                        more: true,
                    }
                } else {
                    piece
                }
            }
            other => other,
        };
        NoWay {
            name: super::group_name(self.search, &way.x),
            part: way.part,
            piece,
        }
    }

    /// How many of the player's Pokémon count for the way's In play part, as the goal check
    /// counts them: by their top cards, at the part's place, each part on its own (so two parts
    /// may count one Pokémon).
    fn counted(&self, s: &Session, way: &Wanted) -> u32 {
        self.in_play(s)
            .iter()
            .filter(|pk| {
                self.is_x(way, pk.top_print, pk.top)
                    && match way.place {
                        Place::InPlay => true,
                        Place::Active => pk.active,
                        Place::Bench => !pk.active,
                    }
            })
            .count() as u32
    }

    /// Whether a Stadium is in play and the deck holds one of another name, which would
    /// replace it once drawn.
    /// Whether a Stadium of another name than the one in play is left in the hand or the deck.
    pub(super) fn another_stadium_left(&self, s: &Session) -> bool {
        let state = s.state();
        let in_play: Vec<&str> = state
            .stadium
            .iter()
            .filter_map(|&id| s.card(id))
            .map(|c| c.name.as_str())
            .collect();
        self.stadium_in_deck_may_help(s)
            || state.players[self.search.player as usize]
                .hand
                .iter()
                .filter_map(|&id| s.card(id))
                .any(|card| card.is_stadium() && !in_play.contains(&card.name.as_str()))
    }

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
            && known_deck(s, self.search.player).iter().any(|(print, n)| {
                *n > 0
                    && cards
                        .of_print(print)
                        .is_some_and(|card| card.is_stadium() && !in_play.contains(&card.name.as_str()))
            })
    }

    /// What the way's part asks of a card that can be X: none when it can't be X; the Energy
    /// piece's cost (an In play part: `Cost::default()`, unread).
    fn x_cost(&self, way: &Wanted, print: &str, card: &Card) -> Option<Cost> {
        if !self.is_x(way, print, card) {
            return None;
        }
        if !way.has_energy() {
            return Some(Cost::default());
        }
        Self::cost_of(way, card)
    }

    /// Whether an Ability of the player's Active is removed (Flutter Mane's Midnight
    /// Fluttering).
    fn active_ability_removed(&self, s: &Session) -> bool {
        let Some(pokemon) = s.state().players[self.search.player as usize]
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

    /// The Bench spots the ways left could use once cards are drawn (`docs/solver.md`, rule 3,
    /// "Board plays before a shuffle"): one for each wanted Pokémon of the line's alternative
    /// not in play where the way wants it, unless a Pokémon in play (each counted for one
    /// way) can evolve into a card that can be X. Errs high: a spot counted too many only
    /// drops a thin.
    pub(super) fn spots_wanted(&self, s: &Session) -> usize {
        let cards = self.search.cards;
        let decklist: Vec<(Print, &Card)> = self
            .decklist_prints(s)
            .into_iter()
            .filter_map(|p| {
                let card = cards.of_print(&p)?;
                Some((p, card))
            })
            .collect();
        let in_play = self.in_play(s);
        let mut used: Vec<Id> = Vec::new();
        let mut spots = 0;
        for way in self.wanted() {
            if self.x_placed(s, way).is_some() {
                continue;
            }
            // The names below each card that can be X in its evolution line.
            let mut below: Vec<&str> = Vec::new();
            for (print, card) in &decklist {
                if !self.is_x(way, print, card) {
                    continue;
                }
                let mut from = card.evolves_from.as_deref();
                while let Some(name) = from.filter(|n| !below.contains(n)) {
                    below.push(name);
                    from = decklist
                        .iter()
                        .find(|(_, c)| c.name == name)
                        .and_then(|(_, c)| c.evolves_from.as_deref());
                }
            }
            match in_play
                .iter()
                .find(|pk| !used.contains(&pk.bottom) && below.contains(&pk.top.name.as_str()))
            {
                Some(pk) => used.push(pk.bottom),
                None => spots += 1,
            }
        }
        spots
    }

    /// The decklist's cards a board rule can play from the hand whatever the ways left read,
    /// tracked by the pieces' draws on top of `pieces_tracked` (M6b 39, the rest): a Stadium
    /// or a card that discards Tools turning an effect off (`off_plays`), and a card that makes
    /// Bench room (`room_plays`).
    pub(super) fn board_plays(&self, s: &Session) -> Vec<Print> {
        self.decklist_prints(s)
            .into_iter()
            .filter(|print| {
                self.search
                    .cards
                    .of_print(print)
                    .is_some_and(|card| card.is_stadium() || discards_tools(card) || makes_bench_room(card))
            })
            .collect()
    }

    /// The cards the ways' requirements read at `s`, for a draw's groups (`docs/solver.md`,
    /// "Draws on pieces"): a superset of what the rules read from here to the end of the turn,
    /// from the decklist, so it only shrinks as the turn goes on. For each goal part's ways:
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
    /// spent), every In hand need's cards (`Rules::groups_for`) and every card whose effect
    /// moves cards.
    pub(super) fn pieces_tracked(&self, s: &Session) -> PiecesTracked {
        let state = s.state();
        let cards = self.search.cards;
        let player = self.search.player;
        let me = &state.players[player as usize];
        let spent = supporter_spent_or_playing(state, cards, player);
        let usable = |card: &Card| !card.is_supporter() || !spent;
        let decklist: Vec<(Print, &Card)> = self
            .decklist_prints(s)
            .into_iter()
            .filter_map(|p| {
                let card = cards.of_print(&p)?;
                Some((p, card))
            })
            .collect();
        let in_hand = |print: &str| me.hand.iter().any(|&id| state.print_of(id) == Some(print));
        let attach_unused = !energy_attached_this_turn(state, player);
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
        let in_play = self.in_play(s);
        let deck = known_deck(s, player);
        let left = |print: &str| in_hand(print) || deck.iter().any(|(q, n)| q == print && *n > 0);
        // With several wanted Pokémon a play toward one can take X out of the Active Spot (an
        // evolve, a switch): what the Active piece reads is tracked whether X is Active or not.
        let several = self
            .board
            .iter()
            .flat_map(|b| &b.alternatives)
            .any(|a| a.wanted.len() > 1);
        // One part's ways read alike: each part once.
        let mut parts: Vec<&Wanted> = Vec::new();
        for way in self
            .board
            .iter()
            .flat_map(|b| &b.alternatives)
            .flat_map(|a| &a.wanted)
        {
            if !parts.iter().any(|w| same_part(w, way)) {
                parts.push(way);
            }
        }
        for way in parts {
            let deck_energy = decklist_energy(s, player);
            let fitting: Vec<(&Print, &Card, Cost)> = decklist
                .iter()
                .filter_map(|(p, c)| Some((p, *c, self.x_cost(way, p, c)?)))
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
                .filter_map(|pk| Some((pk.bottom, self.x_cost(way, pk.top_print, pk.top)?, pk.active)))
                .collect();
            let x_active = xs.iter().any(|&(_, _, active)| active);
            // Another X may still come into play: a card that can be X left in the deck or
            // the hand.
            let more_xs = fitting.iter().any(|(p, _, _)| left(p));
            if way.place == Place::Active && (!x_active || xs.len() > 1 || more_xs || several) {
                for (print, card) in &decklist {
                    if usable(card) && switching(card) {
                        add(&mut tracked, print, None);
                    }
                }
            }
            // The units each X (in play, or a card that can be X left in the hand or the
            // deck, with nothing attached) is short of, and the Energy cards that fill one.
            let mut short_any = false;
            let mut all_short = way.has_energy();
            let mut fills: Vec<&Print> = Vec::new();
            if way.has_energy() {
                for (x, cost, _) in &xs {
                    let (x, cost) = (*x, cost);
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
                    let short = cost.short_printed(card, &[], &deck_energy);
                    if !left(print) || short == u32::MAX {
                        continue;
                    }
                    short_any |= short > 0;
                    all_short = false;
                    for (print, energy) in &decklist {
                        if energy.kind == Kind::Energy
                            && short > 0
                            && cost.short_printed(card, &[energy], &deck_energy) < short
                        {
                            fills.push(print);
                        }
                    }
                }
            }
            // The retreat, when it needs the attachment onto the Active and the attachment
            // isn't X's (an Energy card that gives the units it needs).
            let on_active = me.active.as_ref().and_then(|pk| {
                let holder = s.card(*pk.stack.last()?)?;
                let units: u32 = pk
                    .attached
                    .iter()
                    .filter_map(|&id| s.card(id))
                    .map(|card| cards::energy_provided(card, holder).len() as u32)
                    .sum();
                Some((holder, units))
            });
            let need = continuous::retreat_cost(s, player).saturating_sub(on_active.map_or(0, |(_, u)| u));
            let retreat_may = way.place == Place::Active
                && (!x_active || several)
                && !retreated_this_turn(state, player)
                && attach_unused
                && need > 0
                && (accelerates || !all_short);
            if retreat_may && let Some((holder, _)) = on_active {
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
            let stopped = way.can_attack() && xs.iter().any(|&(x, _, _)| self.stopped(s, way, x));
            if stopped || self.active_ability_removed(s) {
                tracked.attachment_read |= attach_unused;
                for (print, card) in &decklist {
                    if (usable(card) && switching(card)) || card.is_stadium() || card.kind == Kind::Energy {
                        add(&mut tracked, print, None);
                    }
                    if card.is_stadium() && !tracked.stadium_ways.contains(print) {
                        tracked.stadium_ways.push(print.clone());
                    }
                }
            }
        }
        // The Stadium the goal wants in play: its cards, exactly.
        for group in self
            .board
            .iter()
            .flat_map(|b| &b.alternatives)
            .filter_map(|a| a.stadium)
        {
            for (print, card) in &decklist {
                if super::names(group, print, card) {
                    add(&mut tracked, print, None);
                    if !tracked.stadium_ways.contains(print) {
                        tracked.stadium_ways.push(print.clone());
                    }
                }
            }
        }
        // A Stadium in play that lowers what a way can do (Nighttime Mine with a Tera Pokémon a
        // way attacks with, read from its card file: `thin::lowers_for`; a Retreat Cost raised
        // or set while a way moves X into the Active Spot; or one with no card file): every
        // other Stadium is a way, replacing it (#127).
        let xs: Vec<&Card> = decklist
            .iter()
            .filter(|(print, card)| {
                self.board
                    .iter()
                    .flat_map(|b| &b.alternatives)
                    .flat_map(|a| &a.wanted)
                    .any(|way| way.can_attack() && self.is_x(way, print, card))
            })
            .map(|(_, card)| *card)
            .collect();
        let retreat_read = self
            .board
            .iter()
            .flat_map(|b| &b.alternatives)
            .flat_map(|a| &a.wanted)
            .any(|way| way.place == Place::Active);
        let blocking = state.stadium.iter().any(|&id| {
            let def = s.card(id).and_then(|card| cards::of(&card.id));
            super::super::thin::lowers_for(def, &xs, true)
                || (retreat_read && super::super::thin::raises_retreat(def))
        });
        if blocking {
            for (print, card) in &decklist {
                let in_play = state
                    .stadium
                    .iter()
                    .any(|&id| s.card(id).is_some_and(|old| old.name == card.name));
                if card.is_stadium() && !in_play && !tracked.stadium_ways.contains(print) {
                    tracked.stadium_ways.push(print.clone());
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

/// Whether two ways are of the same goal part (they differ only in their put and move).
fn same_part(a: &Wanted, b: &Wanted) -> bool {
    a.part == b.part
        && a.x == b.x
        && a.attacks == b.attacks
        && a.units == b.units
        && a.place == b.place
        && a.count == b.count
}

/// How far a way got before the piece with no way: In play, Active, Energy.
fn rank(piece: &Piece) -> u8 {
    match piece {
        Piece::InPlay { .. } | Piece::InHand { .. } => 0,
        Piece::Active => 1,
        Piece::Energy { .. } => 2,
    }
}

/// Adds the out unless one of its print and place is there.
fn add_out(outs: &mut Vec<Out>, out: Out) {
    if !outs.iter().any(|o| o.print == out.print && o.place == out.place) {
        outs.push(out);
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
