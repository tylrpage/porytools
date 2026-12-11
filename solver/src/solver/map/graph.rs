//! The map (ADR 0010, "A graph of unique nodes"): one node per piece and one per way (an
//! effect of the catalogue and the piece it serves), built for one goal at one position, and
//! the lookup from each card and Ability of the decklist to the pieces it meets and the ways it
//! is. Whether a piece holds is read from the position; whether a way is alive, unmet or dead
//! is worked out from its needs, never stored.

use std::collections::BTreeMap;

use crate::card_data::Cards;
use crate::engine::{Filter, Session};
use crate::game::queries::{
    abilities_used_this_turn, bench_limit, energy_attached_this_turn, retreated_this_turn,
};
use crate::game::{Player, Print};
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
    fn and(&self, filter: &Filter) -> Group {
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
    /// The Active's attached Energy pays its Retreat Cost, as the engine works the cost out.
    /// Energy moved onto the Active serves it.
    RetreatCostPaid,
}

impl Piece {
    /// The place the piece is about, as an effect's moves name places.
    fn spot(&self) -> Option<Spot> {
        match self {
            Piece::Pokemon { at: At::Active, .. } => Some(Spot::Active),
            Piece::Pokemon { at: At::Bench, .. } => Some(Spot::Bench),
            Piece::InHand(_) => Some(Spot::Hand),
            Piece::Attached { to: At::Active, .. } | Piece::RetreatCostPaid => Some(Spot::OnActive),
            Piece::Attached { .. } => Some(Spot::OnBench),
            Piece::Pokemon { at: At::InPlay, .. }
            | Piece::RetreatNotUsed
            | Piece::AttachmentNotUsed
            | Piece::AbilityNotUsed(_)
            | Piece::BenchSpotFree => None,
        }
    }

    /// The piece's cards, for one that counts cards: for the Retreat Cost paid, the Energy
    /// that pays it.
    pub(crate) fn group(&self) -> Option<Group> {
        match self {
            Piece::Pokemon { cards, .. } | Piece::InHand(cards) | Piece::Attached { cards, .. } => {
                Some(cards.clone())
            }
            Piece::RetreatCostPaid => Some(Group {
                group: CardGroup::default(),
                filters: vec![crate::cards::dsl::energy()],
            }),
            Piece::RetreatNotUsed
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
            Spot::OnActive => Some(Piece::Attached {
                cards,
                to: At::Active,
            }),
            Spot::OnBench => Some(Piece::Attached { cards, to: At::Bench }),
            Spot::Discard => None,
        }
    }

    /// When the move serves this piece (it moves the piece's cards to its place: for "in play",
    /// into play from outside it), the pieces the way then needs: the same cards, narrowed by
    /// the move's filter, where the move takes them from; and for a card put onto a Pokémon
    /// (evolving), a Pokémon at the place that those cards evolve from, by the decklist's card
    /// data.
    fn served_by(&self, moved: &Moved, cards: &Cards, prints: &[Print]) -> Option<Vec<Piece>> {
        let in_play = |spot| matches!(spot, Spot::Active | Spot::Bench);
        let serves = match self {
            Piece::Pokemon { at: At::InPlay, .. } => in_play(moved.to) && !in_play(moved.from),
            _ => self.spot() == Some(moved.to),
        };
        if !serves || moved.from == moved.to {
            return None;
        }
        let group = self.group()?.and(&moved.cards);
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
            Piece::RetreatCostPaid => s.retreat_cost_paid(player),
        }
    }

    /// Whether, once false, the piece can't hold again this turn (a limit of the turn spent).
    pub(crate) fn never_again_this_turn(&self) -> bool {
        matches!(self, Piece::RetreatNotUsed | Piece::AttachmentNotUsed)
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
    /// The need its move takes the served cards from (what its choice picks); none for a way
    /// that makes its piece without moving anything.
    pub(crate) moved: Option<usize>,
    /// For evolving, the need that is the Pokémon evolved.
    pub(crate) onto: Option<usize>,
}

/// Whether a way can be played now (ADR 0010): alive (every need holds), unmet (one doesn't,
/// but has a way), dead (one has no way left), dead for the turn when that one can never hold
/// again this turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    Alive,
    Unmet,
    Dead { piece: usize, for_the_turn: bool },
}

/// What a card or Ability of the decklist is on the map.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Looked {
    pub(crate) meets: Vec<usize>,
    pub(crate) is: Vec<usize>,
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
    /// The map of `goal` over the catalogue of `prints`. A way is followed from a piece unless
    /// it needs a piece above it on the path down from the goal (ADR 0010). A piece reached by
    /// several paths is grown on each (once per set of pieces above it), so a way skipped on
    /// one path is still followed on another; each way is one node however often it's found.
    pub(crate) fn build(cards: &Cards, prints: &[Print], goal: Piece) -> Map {
        let mut map = Map {
            catalogue: Catalogue::of(cards, prints),
            pieces: Vec::new(),
            ways: Vec::new(),
            ways_to: Vec::new(),
            root: 0,
            lookup: BTreeMap::new(),
        };
        map.root = map.node(goal);
        map.grow(cards, prints, map.root, &mut Vec::new(), &mut Vec::new());
        for print in prints {
            let meets = (0..map.pieces.len())
                .filter(|&p| map.pieces[p].group().is_some_and(|g| g.passes(cards, print)))
                .collect();
            let is = (0..map.ways.len())
                .filter(|&w| source_print(&map.catalogue.entries[map.ways[w].entry].source) == Some(print))
                .collect();
            map.lookup.insert(print.clone(), Looked { meets, is });
        }
        map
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
    fn grow(
        &mut self,
        cards: &Cards,
        prints: &[Print],
        piece: usize,
        above: &mut Vec<usize>,
        grown: &mut Vec<(usize, Vec<usize>)>,
    ) {
        let mut key = above.clone();
        key.sort_unstable();
        if grown.contains(&(piece, key.clone())) {
            return;
        }
        grown.push((piece, key));
        above.push(piece);
        for entry in 0..self.catalogue.entries.len() {
            let e = &self.catalogue.entries[entry];
            let mut served: Vec<Vec<Piece>> = e
                .moves
                .iter()
                .filter_map(|m| self.pieces[piece].served_by(m, cards, prints))
                .collect();
            if e.makes.contains(&self.pieces[piece]) {
                served.push(Vec::new());
            }
            for by_move in served {
                let own = self.catalogue.entries[entry].needs.clone();
                let mut needs: Vec<usize> = own.into_iter().map(|p| self.node(p)).collect();
                let by_move: Vec<usize> = by_move.into_iter().map(|p| self.node(p)).collect();
                for &n in &by_move {
                    if !needs.contains(&n) {
                        needs.push(n);
                    }
                }
                if needs.iter().any(|n| above.contains(n)) {
                    continue;
                }
                let way = Way {
                    entry,
                    serves: piece,
                    needs: needs.clone(),
                    moved: by_move.first().copied(),
                    onto: by_move.get(1).copied(),
                };
                if !self.ways.contains(&way) {
                    self.ways.push(way);
                    self.ways_to[piece].push(self.ways.len() - 1);
                }
                for need in needs {
                    self.grow(cards, prints, need, above, grown);
                }
            }
        }
        above.pop();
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
        status
    }

    /// Whether the piece has a way that isn't dead.
    pub(crate) fn has_way(&self, piece: usize, s: &Session, player: Player, above: &mut Vec<usize>) -> bool {
        if above.contains(&piece) {
            return false;
        }
        above.push(piece);
        let any = self.ways_to[piece]
            .iter()
            .any(|&w| !matches!(self.status_below(w, s, player, above), Status::Dead { .. }));
        above.pop();
        any
    }
}

/// The card a source is, for the lookup; none for an action of the game.
pub(crate) fn source_print(source: &Source) -> Option<&Print> {
    match source {
        Source::Action(_) => None,
        Source::Trainer(p)
        | Source::AttachTrigger(p)
        | Source::Ability { print: p, .. }
        | Source::Continuous(p) => Some(p),
    }
}
