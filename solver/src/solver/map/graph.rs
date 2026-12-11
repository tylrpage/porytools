//! The map (ADR 0010, "A graph of unique nodes"): one node per piece and one per way (an
//! effect of the catalogue and the piece it serves), built for one goal at one position, and
//! the lookup from each card and Ability of the decklist to the pieces it meets and the ways it
//! is. Whether a piece holds is read from the position; whether a way is alive, unmet or dead
//! is worked out from its needs, never stored.

use std::collections::BTreeMap;

use crate::card_data::Cards;
use crate::engine::{Filter, Session};
use crate::game::queries::retreated_this_turn;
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

    fn describe(&self, cards: &Cards) -> String {
        let mut names: Vec<String> = self.group.names.clone();
        for print in &self.group.prints {
            let name = cards.of_print(print).map_or(print.clone(), |c| c.name.clone());
            if !names.contains(&name) {
                names.push(name);
            }
        }
        let mut out = if names.is_empty() {
            "a Pokémon".to_string()
        } else {
            names.join(" or ")
        };
        for f in &self.filters {
            out.push_str(&format!(" passing {f:?}"));
        }
        out
    }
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
    /// The turn's retreat not used yet: once false, false for the rest of the turn.
    RetreatNotUsed,
    /// The Active's attached Energy pays its Retreat Cost, as the engine works the cost out.
    RetreatCostPaid,
}

impl Piece {
    /// The place the piece is about, as an effect's moves name places.
    fn spot(&self) -> Option<Spot> {
        match self {
            Piece::Pokemon { at: At::Active, .. } => Some(Spot::Active),
            Piece::Pokemon { at: At::Bench, .. } => Some(Spot::Bench),
            Piece::InHand(_) => Some(Spot::Hand),
            Piece::Pokemon { at: At::InPlay, .. } | Piece::RetreatNotUsed | Piece::RetreatCostPaid => None,
        }
    }

    /// The piece's cards, for one that counts cards.
    pub(crate) fn group(&self) -> Option<&Group> {
        match self {
            Piece::Pokemon { cards, .. } | Piece::InHand(cards) => Some(cards),
            Piece::RetreatNotUsed | Piece::RetreatCostPaid => None,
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
            Spot::Discard | Spot::OnActive => None,
        }
    }

    /// When the move serves this piece (it moves the piece's cards to its place), the piece the
    /// way then needs: the same cards, narrowed by the move's filter, where the move takes them
    /// from.
    fn served_by(&self, moved: &Moved) -> Option<Piece> {
        if self.spot() != Some(moved.to) || moved.from == moved.to {
            return None;
        }
        Piece::at(self.group()?.and(&moved.cards), moved.from)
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
            Piece::RetreatNotUsed => !retreated_this_turn(state, player),
            Piece::RetreatCostPaid => s.retreat_cost_paid(player),
        }
    }

    /// Whether, once false, the piece can't hold again this turn (a limit of the turn spent).
    pub(crate) fn never_again_this_turn(&self) -> bool {
        matches!(self, Piece::RetreatNotUsed)
    }

    pub(crate) fn describe(&self, cards: &Cards) -> String {
        match self {
            Piece::Pokemon { cards: g, at } => format!(
                "{} {}",
                g.describe(cards),
                match at {
                    At::Active => "in the Active Spot",
                    At::Bench => "on the Bench",
                    At::InPlay => "in play",
                }
            ),
            Piece::InHand(g) => format!("{} in the hand", g.describe(cards)),
            Piece::RetreatNotUsed => "the retreat not used this turn".into(),
            Piece::RetreatCostPaid => "the Retreat Cost paid".into(),
        }
    }
}

/// A way: an entry of the catalogue and the piece it serves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Way {
    pub(crate) entry: usize,
    pub(crate) serves: usize,
    /// The pieces it needs: the entry's own, then the one its move takes the cards from.
    pub(crate) needs: Vec<usize>,
    /// The need its move takes the served cards from (what its choice picks).
    pub(crate) moved: usize,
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
    /// it needs a piece already above it on the way down from the goal.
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
        map.grow(map.root, &mut Vec::new(), &mut Vec::new());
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

    /// Follows the ways to `piece`, each piece grown once (`grown`).
    fn grow(&mut self, piece: usize, above: &mut Vec<usize>, grown: &mut Vec<usize>) {
        grown.push(piece);
        above.push(piece);
        for entry in 0..self.catalogue.entries.len() {
            let served: Vec<Piece> = self.catalogue.entries[entry]
                .moves
                .iter()
                .filter_map(|m| self.pieces[piece].served_by(m))
                .collect();
            for moved in served {
                let own = self.catalogue.entries[entry].needs.clone();
                let mut needs: Vec<usize> = own.into_iter().map(|p| self.node(p)).collect();
                let moved = self.node(moved);
                if !needs.contains(&moved) {
                    needs.push(moved);
                }
                if needs.iter().any(|n| above.contains(n)) {
                    continue;
                }
                let way = Way {
                    entry,
                    serves: piece,
                    needs: needs.clone(),
                    moved,
                };
                if self.ways.contains(&way) {
                    continue;
                }
                self.ways.push(way);
                self.ways_to[piece].push(self.ways.len() - 1);
                for need in needs {
                    if !grown.contains(&need) {
                        self.grow(need, above, grown);
                    }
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
        Source::Trainer(p) | Source::AttachTrigger(p) | Source::Ability { print: p, .. } => Some(p),
    }
}
