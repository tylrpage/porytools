//! The map (ADR 0010, "A graph of unique nodes"): one node per piece and one per way (an
//! effect of the catalogue and the piece it serves), built for one goal at one position, and
//! the lookup from each card and Ability of the decklist to the pieces it meets and the ways it
//! is. Whether a piece holds is read from the position; whether a way is alive, unmet or dead
//! is worked out from its needs, never stored. A piece the engine works out from the whole
//! position (the Retreat Cost paid) is served by any card put into play, and such a way is
//! judged by the engine on a copy of the position with the card put there.

use std::collections::BTreeMap;

use crate::card_data::Cards;
use crate::engine::{Filter, Put, Session};
use crate::game::queries::{
    abilities_used_this_turn, bench_limit, energy_attached_this_turn, retreated_this_turn,
    stadium_played_this_turn, stadium_used_this_turn, unseen,
};
use crate::game::record::Contents;
use crate::game::{Id, Player, Print};
use crate::solver::CardGroup;
use crate::solver::facts::Spot;

use super::catalogue::{Catalogue, Moved, Source};

/// Cards a piece counts: those in the goal's group (any card when the group is empty), each
/// passing every filter a way narrowed it by.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    pub(crate) group: CardGroup,
    pub(crate) filters: Vec<Filter>,
}

impl Group {
    pub(crate) fn print(print: &str) -> Group {
        Group {
            group: CardGroup {
                names: Vec::new(),
                prints: vec![print.into()],
            },
            filters: Vec::new(),
        }
    }

    pub(crate) fn of(group: &CardGroup) -> Group {
        Group {
            group: group.clone(),
            filters: Vec::new(),
        }
    }

    /// The group narrowed by a filter (a filter that passes every card narrows nothing).
    pub(crate) fn and(&self, filter: &Filter) -> Group {
        let mut out = self.clone();
        if !filter.is_any() && !out.filters.contains(filter) {
            out.filters.push(filter.clone());
        }
        out
    }

    pub(crate) fn passes(&self, cards: &Cards, print: &str) -> bool {
        let Some(card) = cards.of_print(print) else {
            return false;
        };
        let g = &self.group;
        let in_group = (g.names.is_empty() && g.prints.is_empty())
            || g.prints.iter().any(|p| p == print)
            || g.names.contains(&card.name);
        in_group && self.filters.iter().all(|f| f.passes(card))
    }

    /// The Pokémon named as what this group's cards evolve from (the card data's "Evolves
    /// from"), of the decklist's prints in the group; none when no card of it evolves.
    fn evolves_from(&self, cards: &Cards, prints: &[Print]) -> Option<Group> {
        let mut names: Vec<String> = Vec::new();
        for print in prints {
            if !self.passes(cards, print) {
                continue;
            }
            if let Some(from) = cards.of_print(print).and_then(|c| c.evolves_from.clone())
                && !names.contains(&from)
            {
                names.push(from);
            }
        }
        (!names.is_empty()).then(|| Group {
            group: CardGroup {
                names,
                prints: Vec::new(),
            },
            filters: Vec::new(),
        })
    }

    fn describe(&self, cards: &Cards, noun: &str) -> String {
        let mut names: Vec<String> = self.group.names.clone();
        for print in &self.group.prints {
            let name = cards.of_print(print).map_or(print.clone(), |c| c.name.clone());
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut out = if names.is_empty() {
            noun.to_string()
        } else {
            names.join(" or ")
        };
        for f in &self.filters {
            out.push_str(&format!(" passing {}", filter_text(f)));
        }
        out
    }
}

/// A filter's properties, for the dump ("[Energy]", "[Pokemon, OfType(Darkness), …]").
pub(crate) fn filter_text(f: &Filter) -> String {
    let mut out = format!("{:?}", f.all);
    if let Some(or) = &f.or {
        out.push_str(&format!(" or {}", filter_text(or)));
    }
    out
}

/// Where a Pokémon piece counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum At {
    Active,
    Bench,
    /// The Active Spot or the Bench.
    InPlay,
}

/// A piece: a fact about the position (ADR 0010). A goal's pieces and a way's needs are the
/// same thing.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Piece {
    /// One of the player's Pokémon whose top card is in the group, at a place.
    Pokemon { cards: Group, at: At },
    /// A card of the group in the player's hand.
    InHand(Group),
    /// A card of the group in the player's deck as they know it: among their unseen cards
    /// (their deck, and their prizes while they haven't looked at their deck). A search finds
    /// one, or for an unknown prize the engine's `Prizes` chance says whether it is there.
    InDeck(Group),
    /// A card of the group in the player's discard pile (public).
    InDiscard(Group),
    /// A card of the group attached to one of the player's Pokémon at a place (the Active
    /// Spot, or the Bench).
    Attached { cards: Group, to: At },
    /// The turn's retreat not used yet: once false, false for the rest of the turn.
    RetreatNotUsed,
    /// The turn's Energy attachment from the hand not used yet: once false, false for the
    /// rest of the turn.
    AttachmentNotUsed,
    /// A once-a-turn Ability of a Pokémon of this print not used yet: one in play hasn't used
    /// it this turn, or none is in play.
    AbilityNotUsed(Print),
    /// A spot free on the player's Bench.
    BenchSpotFree,
    /// The turn's Stadium play not used yet: once false, false for the rest of the turn.
    StadiumNotPlayed,
    /// A card of the group is the Stadium in play (either player's).
    InStadium(Group),
    /// The player hasn't used the Stadium in play this turn ("Once during each player's
    /// turn"), or none is in play. A Stadium played after it is another card, so it can hold
    /// again.
    StadiumNotUsed,
    /// The Active's attached Energy pays its Retreat Cost, as the engine works the cost out
    /// from the whole position. Judged by the engine: any card put into play serves it when,
    /// on a copy of the position with the card put there, the engine finds the Active fewer
    /// Energy short of its Retreat Cost (`Map::nearer`).
    RetreatCostPaid,
}

impl Piece {
    /// The place the piece is about, as an effect's moves name places.
    fn spot(&self) -> Option<Spot> {
        match self {
            Piece::Pokemon { at: At::Active, .. } => Some(Spot::Active),
            Piece::Pokemon { at: At::Bench, .. } => Some(Spot::Bench),
            Piece::InHand(_) => Some(Spot::Hand),
            Piece::InDeck(_) => Some(Spot::Deck),
            Piece::InDiscard(_) => Some(Spot::Discard),
            Piece::Attached { to: At::Active, .. } => Some(Spot::OnActive),
            Piece::Attached { .. } => Some(Spot::OnBench),
            Piece::InStadium(_) => Some(Spot::Stadium),
            Piece::Pokemon { at: At::InPlay, .. }
            | Piece::StadiumNotUsed
            | Piece::RetreatCostPaid
            | Piece::StadiumNotPlayed
            | Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::AbilityNotUsed(_)
            | Piece::BenchSpotFree => None,
        }
    }

    /// The piece's cards, for one that counts cards.
    pub(crate) fn group(&self) -> Option<Group> {
        match self {
            Piece::Pokemon { cards, .. }
            | Piece::InHand(cards)
            | Piece::InDeck(cards)
            | Piece::InDiscard(cards)
            | Piece::InStadium(cards)
            | Piece::Attached { cards, .. } => Some(cards.clone()),
            Piece::StadiumNotUsed
            | Piece::RetreatCostPaid
            | Piece::StadiumNotPlayed
            | Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::AbilityNotUsed(_)
            | Piece::BenchSpotFree => None,
        }
    }

    /// The same cards at another place, when the map has a kind of piece for that place.
    fn at(cards: Group, spot: Spot) -> Option<Piece> {
        match spot {
            Spot::Active => Some(Piece::Pokemon {
                cards,
                at: At::Active,
            }),
            Spot::Bench => Some(Piece::Pokemon { cards, at: At::Bench }),
            Spot::Hand => Some(Piece::InHand(cards)),
            Spot::Deck => Some(Piece::InDeck(cards)),
            Spot::Discard => Some(Piece::InDiscard(cards)),
            Spot::OnActive => Some(Piece::Attached {
                cards,
                to: At::Active,
            }),
            Spot::OnBench => Some(Piece::Attached { cards, to: At::Bench }),
            Spot::Stadium => Some(Piece::InStadium(cards)),
        }
    }

    /// Whether the engine works the piece out from the whole position, so that any card put
    /// into play may serve it: the Retreat Cost paid.
    pub(crate) fn judged_by_engine(&self) -> bool {
        matches!(self, Piece::RetreatCostPaid)
    }

    /// For a piece judged by the engine, how far it is from holding at the position (0: it
    /// holds): for the Retreat Cost paid, the Energy the Active is short of it.
    fn short(&self, s: &Session, player: Player) -> Option<u32> {
        match self {
            Piece::RetreatCostPaid => s.retreat_short(player),
            _ => None,
        }
    }

    /// When the move serves this piece (it moves the piece's cards to its place: for "in play",
    /// into play from outside it), the pieces the way then needs: the same cards, narrowed by
    /// the move's filter, where the move takes them from; and for a card put onto a Pokémon
    /// (evolving), a Pokémon at the place that those cards evolve from, by the decklist's card
    /// data.
    /// A piece judged by the engine is served by any move that puts a card into play (onto a
    /// Pokémon, onto the Bench, evolving, the Stadium) or onto another Pokémon, of any card the
    /// move passes, and by any move of a Benched Pokémon to the Active Spot (a switch, or the
    /// promotion when the Active leaves play), since the piece reads whatever Pokémon is
    /// Active.
    fn served_by(&self, moved: &Moved, cards: &Cards, prints: &[Print]) -> Option<Vec<Piece>> {
        let in_play = |spot| matches!(spot, Spot::Active | Spot::Bench);
        let serves = match self {
            Piece::Pokemon { at: At::InPlay, .. } => in_play(moved.to) && !in_play(moved.from),
            _ if self.judged_by_engine() => {
                let put =
                    !matches!(moved.to, Spot::Hand | Spot::Discard | Spot::Deck) && !in_play(moved.from);
                let switched = moved.from == Spot::Bench && moved.to == Spot::Active;
                put || switched
            }
            _ => self.spot() == Some(moved.to),
        };
        if !serves || moved.from == moved.to {
            return None;
        }
        let mut group = if self.judged_by_engine() {
            Group::of(&CardGroup::default())
        } else {
            self.group()?
        }
        .and(&moved.cards);
        // Only a Pokémon is in the Active Spot or on the Bench (rulebook).
        if self.judged_by_engine() && in_play(moved.from) {
            group = group.and(&crate::cards::dsl::pokemon());
        }
        let mut needs = vec![Piece::at(group.clone(), moved.from)?];
        if moved.onto {
            let at = match moved.to {
                Spot::Active => At::Active,
                Spot::Bench => At::Bench,
                _ => return None,
            };
            needs.push(Piece::Pokemon {
                cards: group.evolves_from(cards, prints)?,
                at,
            });
        }
        Some(needs)
    }

    /// Whether the piece holds at the position, for the player.
    pub(crate) fn holds(&self, s: &Session, player: Player) -> bool {
        let state = s.state();
        let me = &state.players[player as usize];
        let cards = s.card_data();
        let passes = |group: &Group, id| state.print_of(id).is_some_and(|p| group.passes(cards, p));
        match self {
            Piece::Pokemon { cards: group, at } => {
                let active = me.active.iter();
                let bench = me.bench.iter();
                let pokemon: Vec<_> = match at {
                    At::Active => active.collect(),
                    At::Bench => bench.collect(),
                    At::InPlay => active.chain(bench).collect(),
                };
                pokemon
                    .iter()
                    .any(|pk| pk.stack.last().is_some_and(|&id| passes(group, id)))
            }
            Piece::InHand(group) => me.hand.iter().any(|&id| passes(group, id)),
            Piece::InDiscard(group) => me.discard.iter().any(|&id| passes(group, id)),
            Piece::InDeck(group) => in_deck(s, player)
                .iter()
                .any(|(print, _)| group.passes(cards, print)),
            Piece::Attached { cards: group, to } => {
                let active = me.active.iter();
                let bench = me.bench.iter();
                let mut pokemon: Box<dyn Iterator<Item = _>> = match to {
                    At::Active => Box::new(active),
                    At::Bench => Box::new(bench),
                    At::InPlay => Box::new(active.chain(bench)),
                };
                pokemon.any(|pk| pk.attached.iter().any(|&id| passes(group, id)))
            }
            Piece::RetreatNotUsed => !retreated_this_turn(state, player),
            Piece::AttachmentNotUsed => !energy_attached_this_turn(state, player),
            Piece::AbilityNotUsed(print) => {
                let used = abilities_used_this_turn(state);
                let of_print: Vec<_> = me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .filter(|pk| pk.stack.last().and_then(|&id| state.print_of(id)) == Some(print.as_str()))
                    .collect();
                of_print.is_empty() || of_print.iter().any(|pk| !used.contains(&pk.stack[0]))
            }
            Piece::BenchSpotFree => me.bench.len() < bench_limit(state, player),
            Piece::StadiumNotPlayed => !stadium_played_this_turn(state, cards, player),
            Piece::InStadium(group) => state.stadium.iter().any(|&id| passes(group, id)),
            Piece::StadiumNotUsed => state
                .stadium
                .last()
                .is_none_or(|&card| !stadium_used_this_turn(state, player, card)),
            Piece::RetreatCostPaid => s.retreat_cost_paid(player),
        }
    }

    /// Whether the piece is `other` narrowed: the same kind at the same place, the same group,
    /// and every filter of `other`'s among its own, so it holds only when `other` does.
    fn narrows(&self, other: &Piece) -> bool {
        let same_place =
            std::mem::discriminant(self) == std::mem::discriminant(other) && self.spot() == other.spot();
        match (self.group(), other.group()) {
            (Some(mine), Some(theirs)) => {
                same_place
                    && mine.group == theirs.group
                    && theirs.filters.iter().all(|f| mine.filters.contains(f))
            }
            _ => false,
        }
    }

    /// Whether, once false, the piece can't hold again this turn (a limit of the turn spent).
    pub(crate) fn never_again_this_turn(&self) -> bool {
        matches!(
            self,
            Piece::RetreatNotUsed | Piece::AttachmentNotUsed | Piece::StadiumNotPlayed
        )
    }

    pub(crate) fn describe(&self, cards: &Cards) -> String {
        match self {
            Piece::Pokemon { cards: g, at } => format!(
                "{} {}",
                g.describe(cards, "a Pokémon"),
                match at {
                    At::Active => "in the Active Spot",
                    At::Bench => "on the Bench",
                    At::InPlay => "in play",
                }
            ),
            Piece::InHand(g) => format!("{} in the hand", g.describe(cards, "a card")),
            Piece::InDeck(g) => format!("{} in the deck", g.describe(cards, "a card")),
            Piece::InDiscard(g) => format!("{} in the discard pile", g.describe(cards, "a card")),
            Piece::Attached { cards: g, to } => format!(
                "{} attached to {}",
                g.describe(cards, "a card"),
                match to {
                    At::Active => "the Active",
                    At::Bench => "a Benched Pokémon",
                    At::InPlay => "a Pokémon in play",
                }
            ),
            Piece::RetreatNotUsed => "the retreat not used this turn".into(),
            Piece::AttachmentNotUsed => "the Energy attachment not used this turn".into(),
            Piece::AbilityNotUsed(print) => format!(
                "{}'s Ability not used this turn",
                cards.of_print(print).map_or(print.clone(), |c| c.name.clone())
            ),
            Piece::BenchSpotFree => "a Bench spot free".into(),
            Piece::StadiumNotPlayed => "the Stadium play not used this turn".into(),
            Piece::InStadium(g) => format!("{} the Stadium in play", g.describe(cards, "a Stadium")),
            Piece::StadiumNotUsed => "the Stadium in play not used this turn".into(),
            Piece::RetreatCostPaid => "the Retreat Cost paid".into(),
        }
    }
}

/// A way: an entry of the catalogue and the piece it serves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Way {
    pub(crate) entry: usize,
    pub(crate) serves: usize,
    /// The pieces it needs: the entry's own, then the one its move takes the cards from, then
    /// for evolving the Pokémon evolved.
    pub(crate) needs: Vec<usize>,
    /// The need its move takes the served cards from (what its choice picks).
    pub(crate) moved: Option<usize>,
    /// For evolving, the need that is the Pokémon evolved.
    pub(crate) onto: Option<usize>,
    /// Where its move puts the cards.
    pub(crate) to: Spot,
    /// A draw (ADR 0010): whichever cards come off the deck, so nothing is under it in the
    /// map. Its need of a card of the piece's group in the deck (as the player knows it) is a
    /// condition read from the position, never grown.
    pub(crate) drawn: bool,
}

/// Whether a way can be played now (ADR 0010): alive (every need holds), unmet (one doesn't,
/// but has a way), dead (one has no way left), dead for the turn when that one can never hold
/// again this turn; and for a way to a piece judged by the engine, with every need holding,
/// no nearer when on a copy of the position with its card put into play the piece is no
/// nearer holding (`Map::nearer`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Alive,
    Unmet,
    Dead { piece: usize, for_the_turn: bool },
    NoNearer,
}

/// What a card or Ability of the decklist is on the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Looked {
    pub(crate) meets: Vec<usize>,
    pub(crate) is: Vec<usize>,
}

/// Growing the map: the pieces above on this path, each (piece, pieces above) grown so far,
/// and the build's deadline (`past` once it has passed).
struct Grow {
    above: Vec<usize>,
    grown: Vec<(usize, Vec<usize>)>,
    deadline: Option<std::time::Instant>,
    past: bool,
}

/// The map for one goal piece at one position.
#[derive(Clone, Debug)]
pub(crate) struct Map {
    pub(crate) catalogue: Catalogue,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) ways: Vec<Way>,
    /// Per piece, the ways that serve it.
    pub(crate) ways_to: Vec<Vec<usize>>,
    pub(crate) root: usize,
    pub(crate) lookup: BTreeMap<Print, Looked>,
}

impl Map {
    /// As `build_by`, with no deadline.
    #[cfg(test)]
    pub(crate) fn build(cards: &Cards, prints: &[Print], goal: Piece) -> Map {
        Map::build_by(cards, prints, goal, None).expect("no deadline")
    }

    /// The map of `goal` over the catalogue of `prints`. A way is followed from a piece unless
    /// it needs a piece above it on the path down from the goal (ADR 0010). A piece reached by
    /// several paths is grown on each (once per set of pieces above it), so a way skipped on
    /// one path is still followed on another; each way is one node however often it's found.
    /// Gives up once `deadline` has passed while the map grows, with the pieces and ways it
    /// had then.
    pub(crate) fn build_by(
        cards: &Cards,
        prints: &[Print],
        goal: Piece,
        deadline: Option<std::time::Instant>,
    ) -> Result<Map, (usize, usize)> {
        let mut map = Map {
            catalogue: Catalogue::of(cards, prints),
            pieces: Vec::new(),
            ways: Vec::new(),
            ways_to: Vec::new(),
            root: 0,
            lookup: BTreeMap::new(),
        };
        map.root = map.node(goal);
        let mut grow = Grow {
            above: Vec::new(),
            grown: Vec::new(),
            deadline,
            past: false,
        };
        map.grow(cards, prints, map.root, &mut grow);
        if grow.past {
            return Err((map.pieces.len(), map.ways.len()));
        }
        for print in prints {
            let meets = (0..map.pieces.len())
                .filter(|&p| map.pieces[p].group().is_some_and(|g| g.passes(cards, print)))
                .collect();
            let is = (0..map.ways.len())
                .filter(|&w| source_print(&map.catalogue.entries[map.ways[w].entry].source) == Some(print))
                .collect();
            map.lookup.insert(print.clone(), Looked { meets, is });
        }
        Ok(map)
    }

    fn node(&mut self, piece: Piece) -> usize {
        if let Some(i) = self.pieces.iter().position(|p| *p == piece) {
            return i;
        }
        self.pieces.push(piece);
        self.ways_to.push(Vec::new());
        self.pieces.len() - 1
    }

    /// Follows the ways to `piece` with `above` the pieces above it on this path, each (piece,
    /// pieces above) grown once (`grown`): an entry serves it by a move that ends at the
    /// piece's place, or by making it outright.
    fn grow(&mut self, cards: &Cards, prints: &[Print], piece: usize, g: &mut Grow) {
        if g.past || g.deadline.is_some_and(|d| std::time::Instant::now() > d) {
            g.past = true;
            return;
        }
        let mut key = g.above.clone();
        key.sort_unstable();
        if g.grown.contains(&(piece, key.clone())) {
            return;
        }
        g.grown.push((piece, key));
        g.above.push(piece);
        for entry in 0..self.catalogue.entries.len() {
            let e = &self.catalogue.entries[entry];
            let served: Vec<(Vec<Piece>, Spot, bool)> = e
                .moves
                .iter()
                .filter_map(|m| Some((self.pieces[piece].served_by(m, cards, prints)?, m.to, m.drawn)))
                .collect();
            for (by_move, to, drawn) in served {
                let own = self.catalogue.entries[entry].needs.clone();
                let mut needs: Vec<usize> = own.into_iter().map(|p| self.node(p)).collect();
                let by_move: Vec<usize> = by_move.into_iter().map(|p| self.node(p)).collect();
                for &n in &by_move {
                    if !needs.contains(&n) {
                        needs.push(n);
                    }
                }
                if needs.iter().any(|&n| self.above(n, &g.above)) {
                    continue;
                }
                let way = Way {
                    entry,
                    serves: piece,
                    needs: needs.clone(),
                    moved: by_move.first().copied(),
                    onto: by_move.get(1).copied(),
                    to,
                    drawn,
                };
                let deck = way.moved.filter(|_| drawn);
                if !self.ways.contains(&way) {
                    self.ways.push(way);
                    self.ways_to[piece].push(self.ways.len() - 1);
                }
                for need in needs {
                    if Some(need) != deck {
                        self.grow(cards, prints, need, g);
                    }
                }
            }
        }
        g.above.pop();
    }

    /// The way's status at the position.
    pub(crate) fn status(&self, way: usize, s: &Session, player: Player) -> Status {
        self.status_below(way, s, player, &mut Vec::new())
    }

    fn status_below(&self, way: usize, s: &Session, player: Player, above: &mut Vec<usize>) -> Status {
        let mut status = Status::Alive;
        for &need in &self.ways[way].needs {
            if self.pieces[need].holds(s, player) {
                continue;
            }
            if self.has_way(need, s, player, above) {
                status = Status::Unmet;
            } else {
                return Status::Dead {
                    piece: need,
                    for_the_turn: self.pieces[need].never_again_this_turn(),
                };
            }
        }
        let w = &self.ways[way];
        if status == Status::Alive
            && self.pieces[w.serves].judged_by_engine()
            && self.nearer(way, s, player).is_none()
        {
            return Status::NoNearer;
        }
        status
    }

    /// For a way to a piece judged by the engine, with the card it moves where its move takes
    /// it from: the first card (passing the need it is taken from) and place it can be put at
    /// (each Pokémon at the move's place; for evolving, one whose top card the card's "Evolves
    /// from" names) for which, on a copy of the position with the card put there
    /// (`Session::with_card_put`), the engine finds the piece nearer holding. None when no
    /// card and place does: the card does nothing for it on this board.
    pub(crate) fn nearer(&self, way: usize, s: &Session, player: Player) -> Option<(Id, Put)> {
        let w = &self.ways[way];
        let piece = &self.pieces[w.serves];
        let now = piece.short(s, player)?;
        let moved = &self.pieces[w.moved?];
        let group = moved.group()?;
        let state = s.state();
        let cards = s.card_data();
        let me = &state.players[player as usize];
        let print = |id: Id| state.print_of(id).and_then(|p| cards.of_print(p));
        let bottoms = |at: At| -> Vec<Id> {
            match at {
                At::Active => me.active.iter().map(|pk| pk.stack[0]).collect(),
                At::Bench => me.bench.iter().map(|pk| pk.stack[0]).collect(),
                At::InPlay => me.active.iter().chain(&me.bench).map(|pk| pk.stack[0]).collect(),
            }
        };
        // A Benched Pokémon is judged by its top card and put by its bottom card.
        let top_of = |id: Id| {
            me.bench
                .iter()
                .find(|pk| pk.stack[0] == id)
                .and_then(|pk| pk.stack.last().copied())
                .unwrap_or(id)
        };
        let from: Vec<Id> = match moved {
            Piece::Pokemon { at: At::Bench, .. } => me.bench.iter().map(|pk| pk.stack[0]).collect(),
            Piece::InHand(_) => me.hand.clone(),
            Piece::InDiscard(_) => me.discard.clone(),
            Piece::Attached { to, .. } => me
                .active
                .iter()
                .filter(|_| *to != At::Bench)
                .chain(me.bench.iter().filter(|_| *to != At::Active))
                .flat_map(|pk| pk.attached.iter().copied())
                .collect(),
            _ => return None,
        };
        let top_name = |bottom: Id| {
            me.active
                .iter()
                .chain(&me.bench)
                .find(|pk| pk.stack[0] == bottom)
                .and_then(|pk| pk.stack.last())
                .and_then(|&id| print(id))
                .map(|c| c.name.clone())
        };
        for card in from {
            if !state
                .print_of(top_of(card))
                .is_some_and(|p| group.passes(cards, p))
            {
                continue;
            }
            let puts: Vec<Put> = match (w.to, w.onto.is_some()) {
                (Spot::OnActive, _) => bottoms(At::Active).into_iter().map(Put::Onto).collect(),
                (Spot::OnBench, _) => bottoms(At::Bench).into_iter().map(Put::Onto).collect(),
                (Spot::Active | Spot::Bench, true) => {
                    let at = if w.to == Spot::Active {
                        At::Active
                    } else {
                        At::Bench
                    };
                    let evolves_from = print(card).and_then(|c| c.evolves_from.clone());
                    bottoms(at)
                        .into_iter()
                        .filter(|&b| evolves_from.is_some() && top_name(b) == evolves_from)
                        .map(Put::Evolved)
                        .collect()
                }
                (Spot::Bench, false) => vec![Put::Benched],
                (Spot::Active, false) => vec![Put::Active],
                (Spot::Stadium, _) => vec![Put::Stadium],
                _ => Vec::new(),
            };
            for put in puts {
                let copy = s.with_card_put(card, put);
                if piece.short(&copy, player).is_some_and(|after| after < now) {
                    return Some((card, put));
                }
            }
        }
        None
    }

    /// Whether the piece is one above it on the path, or holds only when one above does (the
    /// same cards at the same place, narrowed further: "a Basic Fighting Energy passing
    /// Night Stretcher's filter in the hand" under "a Basic Fighting Energy in the hand").
    pub(crate) fn above(&self, piece: usize, above: &[usize]) -> bool {
        above
            .iter()
            .any(|&a| a == piece || self.pieces[piece].narrows(&self.pieces[a]))
    }

    /// Whether the way is dead for the turn at the position (ADR 0010): a need that is a limit
    /// of the turn, spent (the retreat or the turn's attachment used), so no play this turn
    /// makes it again.
    pub(crate) fn dead_for_the_turn(&self, way: usize, s: &Session, player: Player) -> bool {
        self.ways[way]
            .needs
            .iter()
            .any(|&n| self.pieces[n].never_again_this_turn() && !self.pieces[n].holds(s, player))
    }

    /// Whether the piece has a way that isn't dead.
    pub(crate) fn has_way(&self, piece: usize, s: &Session, player: Player, above: &mut Vec<usize>) -> bool {
        if self.above(piece, above) {
            return false;
        }
        above.push(piece);
        let any = self.ways_to[piece].iter().any(|&w| {
            !matches!(
                self.status_below(w, s, player, above),
                Status::Dead { .. } | Status::NoNearer
            )
        });
        above.pop();
        any
    }
}

/// The player's deck as they know it, by print: their unseen cards (`unseen`: their decklist
/// less every card of theirs known to be elsewhere), which hold their unknown prizes too until
/// they look at their deck. Empty when the record doesn't hold their decklist.
pub(crate) fn in_deck(s: &Session, player: Player) -> Contents {
    match &s.record().start.players[player as usize].deck.contents {
        Some(list) => unseen(s.state(), list, player),
        None => Contents::new(),
    }
}

/// The card a source is, for the lookup; none for an action of the game.
pub(crate) fn source_print(source: &Source) -> Option<&Print> {
    match source {
        Source::Action(_) => None,
        Source::Trainer(p)
        | Source::AttachTrigger(p)
        | Source::Stadium(p)
        | Source::Ability { print: p, .. } => Some(p),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::cards;

    const NIGHT_STRETCHER: &str = "ASC-196";
    const ULTRA_BALL: &str = "MEG-131";
    const LILLIES_DETERMINATION: &str = "MEG-119";
    const FIGHTING: &str = "MEE-14";

    /// The ways to a piece, by name.
    fn ways_to(map: &Map, piece: usize) -> Vec<String> {
        map.ways_to[piece]
            .iter()
            .map(|&w| map.way_name(w, cards()))
            .collect()
    }

    #[test]
    fn the_owners_example_basic_fighting_energy_from_the_discard_pile_or_a_draw() {
        // `docs/solver.md`, "The owner's example": the goal a Basic Fighting Energy in the hand.
        let prints: Vec<Print> = [NIGHT_STRETCHER, ULTRA_BALL, LILLIES_DETERMINATION, FIGHTING]
            .map(String::from)
            .to_vec();
        let goal = Piece::InHand(Group::of(&CardGroup {
            names: vec!["Basic Fighting Energy".into()],
            prints: Vec::new(),
        }));
        let map = Map::build(cards(), &prints, goal);
        let ways = ways_to(&map, map.root);
        // Night Stretcher takes one back from the discard pile; Lillie's Determination draws;
        // Ultra Ball's search is a way only with a need no card of the decklist passes (a Basic
        // Fighting Energy that is a Pokémon), so it is never played for it.
        assert_eq!(ways, ["Night Stretcher", "Ultra Ball", "Lillie's Determination"]);
        let ball = map.ways_to[map.root][1];
        let need = &map.pieces[map.ways[ball].moved.unwrap()];
        assert!(matches!(need, Piece::InDeck(_)), "{need:?}");
        let group = need.group().unwrap();
        assert!(!prints.iter().any(|p| group.passes(cards(), p)), "{need:?}");
        // The discard pile piece Night Stretcher needs: the retreat discarding it from the
        // Active is a way; Ultra Ball's discard isn't, as it needs the Energy in the hand, the
        // piece at the root.
        let discard = map
            .pieces
            .iter()
            .position(|p| matches!(p, Piece::InDiscard(_)))
            .unwrap();
        assert_eq!(ways_to(&map, discard), ["retreat"]);
        // The draw needs a Basic Fighting Energy in the deck.
        let lillies = map.ways_to[map.root]
            .iter()
            .find(|&&w| map.way_name(w, cards()) == "Lillie's Determination")
            .unwrap();
        assert!(
            map.ways[*lillies]
                .needs
                .iter()
                .any(|&n| matches!(map.pieces[n], Piece::InDeck(_))),
            "{:?}",
            map.ways[*lillies]
        );
    }
}
