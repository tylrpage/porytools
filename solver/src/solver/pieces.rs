//! Goal parts declare pieces (`docs/solver.md`, "One model: goal parts declare pieces", ADR
//! 0008). A goal part only says which **pieces** it needs; each piece has **ways**, and the
//! getting rules (`rules.rs`), the outs, the harmless test and the draw groups read only the
//! cards the ways left need and how many (`Need`, `Needs`), never the goal's parts.
//!
//! So far the In hand piece (M6b 14): N cards of a group in the hand at the end. Its one way
//! is holding them, which no fact of the turn prunes, so its need is the same all turn. The In
//! play and Active pieces are on the loop since M6b 16, Can attack's since M6b 17
//! (`rules/board.rs`: their ways, read from the board); their outs, piece with no way and draw
//! groups read those ways' requirements (`rules/piece_outs.rs`, M6b 25), so `Needs` reads the
//! goal for them.

use crate::card_data::{Card, Kind};

use super::reach::names;
use super::{CardGroup, Goal};

/// Something a goal needs to be true that may be missing at a node.
#[derive(Clone, Copy, Debug)]
pub(super) enum Piece<'g> {
    /// At least `at_least` cards of `cards` in the hand at the end.
    InHand { cards: &'g CardGroup, at_least: u32 },
}

/// What a way left needs: `count` cards of `cards` in the hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Need<'g> {
    pub(super) cards: &'g CardGroup,
    pub(super) count: u32,
}

impl<'g> Piece<'g> {
    /// What the piece's ways left need. In hand: its one way is holding the cards.
    pub(super) fn needs(&self) -> Vec<Need<'g>> {
        match *self {
            Piece::InHand { cards, at_least } => vec![Need {
                cards,
                count: at_least,
            }],
        }
    }
}

/// The pieces the goal's parts declare, as alternatives (its `or`s spread out), each the
/// pieces of one way through the `or`s. `None` when a part's pieces aren't on the model yet.
pub(super) fn alternatives(goal: &Goal) -> Option<Vec<Vec<Piece<'_>>>> {
    Some(match goal {
        Goal::InHand { cards, at_least } => vec![vec![Piece::InHand {
            cards,
            at_least: *at_least,
        }]],
        Goal::Or { parts } => {
            let mut all = Vec::new();
            for part in parts {
                all.extend(alternatives(part)?);
            }
            all
        }
        Goal::And { parts } => {
            let mut all = vec![Vec::new()];
            for part in parts {
                let alts = alternatives(part)?;
                all = all
                    .iter()
                    .flat_map(|a| {
                        alts.iter().map(move |b| {
                            let mut both = a.clone();
                            both.extend(b.iter().copied());
                            both
                        })
                    })
                    .collect();
            }
            all
        }
        Goal::InPlay { .. } | Goal::CanAttack { .. } | Goal::EnergyAttached { .. } => return None,
    })
}

/// What the ways left of an alternative's pieces need, in the pieces' order.
pub(super) fn needs<'g>(pieces: &[Piece<'g>]) -> Vec<Need<'g>> {
    pieces.iter().flat_map(Piece::needs).collect()
}

/// What the ways of the goal's pieces need, every alternative together: what the outs, the
/// harmless test, the classes and the draw groups read in place of the goal. A superset of
/// what the line toward one alternative reads, fixed for the turn.
#[derive(Clone, Debug)]
pub(super) enum Needs<'g> {
    /// A goal whose pieces are on the model: the cards their ways need.
    Cards(Vec<Need<'g>>),
    /// A goal not on it yet (M6b's pieces, the reference search's other goals): read from the
    /// goal's parts.
    Goal(&'g Goal),
}

impl<'g> Needs<'g> {
    pub(super) fn of(goal: &'g Goal) -> Needs<'g> {
        match alternatives(goal) {
            Some(alternatives) => {
                Needs::Cards(alternatives.iter().flat_map(|pieces| needs(pieces)).collect())
            }
            None => Needs::Goal(goal),
        }
    }

    /// Whether a way may tell this card apart from others of its kind: one needs its name or
    /// print.
    pub(super) fn names(&self, print: &str, card: &Card) -> bool {
        match self {
            Needs::Cards(needs) => needs.iter().any(|need| names(need.cards, print, card)),
            Needs::Goal(goal) => goal.may_tell_apart(print, card),
        }
    }

    /// Whether the card is one a way needs, for the outs: as `names`, but an Energy attached
    /// part's Energy only when it may count for its type.
    pub(super) fn out(&self, print: &str, card: &Card) -> bool {
        match self {
            Needs::Cards(_) => self.names(print, card),
            Needs::Goal(goal) => goal_names(goal, print, card),
        }
    }

    /// Whether every way needs its cards only in the hand: nothing has to be put into play.
    pub(super) fn only_the_hand(&self) -> bool {
        match self {
            Needs::Cards(_) => true,
            Needs::Goal(goal) => super::reach::reads_only_the_hand(goal),
        }
    }
}

/// Whether the goal names the card: a card of an In hand or In play part's group, the Pokémon
/// of a Can attack or Energy attached part, the Energy an Energy attached part counts.
fn goal_names(goal: &Goal, print: &str, card: &Card) -> bool {
    match goal {
        Goal::InHand { cards, .. } | Goal::InPlay { cards, .. } => names(cards, print, card),
        Goal::CanAttack { pokemon, .. } => card.name == *pokemon,
        Goal::EnergyAttached { pokemon, energy, .. } => {
            card.name == *pokemon
                || match energy {
                    Some(energy) => crate::cards::energy_may_provide(card)
                        .iter()
                        .any(|u| u.counts_for(energy)),
                    None => card.kind == Kind::Energy,
                }
        }
        Goal::And { parts } | Goal::Or { parts } => parts.iter().any(|g| goal_names(g, print, card)),
    }
}
