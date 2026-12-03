//! Replay knowledge: what a viewpoint's player knew at a node (`docs/replay-viewer.md`,
//! "Knowledge"). Computed from the record, the node and the viewer, never read straight off
//! the folded state: a Live import holds your filled-in prizes, which you didn't know until
//! your first deck search.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::fold::fold;
use super::project::project;
use super::queries::has_seen_deck;
use super::record::{Id, Player, Print, Record, RecordError, Viewer};

mod opponent_deck;
mod own_deck;
pub use opponent_deck::{OpponentDeck, opponent_deck};
pub(crate) use own_deck::after_deck_search;
pub use own_deck::{OwnDeck, PrizeWeights};

/// What the viewer knew at a node, per player (index = player).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Knowledge {
    pub players: [SideKnowledge; 2],
}

/// What the viewer knew of one player's cards.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SideKnowledge {
    /// The player's prizes, in the state's order: face up (with `card`) where the viewer
    /// knew them, else face down. Prizes have no order, even face up.
    pub prizes: Vec<KnownCard>,
    /// The player's own deck pool and prizes split by what they knew (M5 02): only for the
    /// viewer's own side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub own_deck: Option<OwnDeck>,
    /// The opponent's deck list groups (`opponent_deck`): set
    /// on a single viewer's opponent's side by the WASM `knowledge`, else absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opponent_deck: Option<OpponentDeck>,
}

/// A card instance as the viewer knew it: `card` when they knew its identity.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KnownCard {
    pub id: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub card: Option<Print>,
}

/// What `viewer` knew at `node` (`None`: the start). A player record holds only its own
/// player's knowledge.
pub fn knowledge(record: &Record, node: Option<usize>, viewer: Player) -> Result<Knowledge, RecordError> {
    // `truth`: everything the record holds. `seen`: the viewer's projection, what they saw
    // happen. A Live import from your viewpoint is both: it holds your filled-in prizes.
    let truth = fold(record, node)?;
    let seen = match record.viewpoint {
        Viewer::All => fold(&project(record, viewer)?, node)?,
        Viewer::Player(p) if p == viewer => truth.clone(),
        Viewer::Player(_) => {
            return Err(RecordError::record(
                "a player record holds only its player's knowledge",
            ));
        }
    };
    let searched = has_seen_deck(&seen, viewer, seen.turn);
    let side = |player: Player| {
        let prizes = truth.players[player as usize]
            .prizes
            .iter()
            .map(|&id| KnownCard {
                id,
                // Your own prizes: face down until your first deck search, then all known
                // (as far as the record knows them). The opponent's: only where revealed.
                card: if player == viewer {
                    searched.then(|| truth.print_of(id)).flatten()
                } else {
                    seen.print_of(id)
                }
                .map(str::to_string),
            })
            .collect();
        SideKnowledge {
            prizes,
            ..SideKnowledge::default()
        }
    };
    let mut players = [side(0), side(1)];
    players[viewer as usize].own_deck = own_deck::own_deck(record, &truth, node, viewer)?.map(|(own, _)| own);
    Ok(Knowledge { players })
}

/// `player`'s own deck as they knew it at `node` (as `knowledge`), with their prizes'
/// weights for the engine's chances; `None` when the record doesn't know their decklist.
pub(crate) fn own_deck_with_weights(
    record: &Record,
    node: Option<usize>,
    player: Player,
) -> Result<Option<(OwnDeck, PrizeWeights)>, RecordError> {
    let truth = fold(record, node)?;
    own_deck::own_deck(record, &truth, node, player)
}

/// Whose knowledge the replay view shows (`GLOSSARY.md`, Viewpoint): one player's, or Both
/// players, each side as its owner knew it. Never the record's full truth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewpoint {
    Player(Player),
    Both,
}

/// What `viewpoint` knew at `node`. Both players (an all-seeing record only): each side whole
/// from its owner's knowledge. A player knows at least as much about their own cards as
/// their opponent does (owner call, 2026-11-30); the rare opposite case is ignored.
pub fn knowledge_for(
    record: &Record,
    node: Option<usize>,
    viewpoint: Viewpoint,
) -> Result<Knowledge, RecordError> {
    match viewpoint {
        Viewpoint::Player(p) => knowledge(record, node, p),
        Viewpoint::Both => {
            let [first, _] = knowledge(record, node, 0)?.players;
            let [_, second] = knowledge(record, node, 1)?.players;
            Ok(Knowledge {
                players: [first, second],
            })
        }
    }
}
