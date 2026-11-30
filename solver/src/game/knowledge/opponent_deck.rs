//! The opponent's deck list (`docs/replay-viewer.md`, "Knowledge"): In their deck or hand,
//! and Seen this game. Both come from walking the viewer's record change by change, since
//! a card that goes into the deck pool stops being an instance the state can point at.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::game::fold::{apply_change, begin_action, face_down_now, finish_action};
use crate::game::project::project;
use crate::game::record::{Contents, Id, Player, Print, Record, RecordError, Viewer};
use crate::game::state::State;

/// Card names by print, for the prints a record holds. The groups go by name: a Live
/// import may name two copies of a card by different prints.
pub type CardNames = BTreeMap<Print, String>;

/// What the viewer knew of their opponent's deck and hand.
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OpponentDeck {
    /// Cards that went into their deck or hand while the viewer knew them (their face-up
    /// hand cards included, known top and bottom cards not), less one per card of that name
    /// seen coming out of either since. Their draws don't clear it. One print per name (the
    /// last shown), by name.
    pub in_deck_or_hand: Contents,
    /// Per name, the most of their cards the viewer knew at one node, In their deck or hand
    /// included. One print per name (the last shown), by name.
    pub seen_this_game: Contents,
}

/// The opponent's deck list as `viewer` knew it at `node` (`None`: the start). A print
/// missing from `names` is its own name.
pub fn opponent_deck(
    record: &Record,
    node: Option<usize>,
    viewer: Player,
    names: &CardNames,
) -> Result<OpponentDeck, RecordError> {
    if viewer > 1 {
        return Err(RecordError::record(format!("no player {viewer}")));
    }
    let seen: Cow<Record> = match record.viewpoint {
        Viewer::All => Cow::Owned(project(record, viewer)?),
        Viewer::Player(p) if p == viewer => Cow::Borrowed(record),
        Viewer::Player(_) => {
            return Err(RecordError::record(
                "a player record holds only its player's knowledge",
            ));
        }
    };
    let name = |print: &str| names.get(print).map_or(print, String::as_str).to_string();
    // The print each name last showed as.
    let mut face: BTreeMap<String, Print> = BTreeMap::new();
    let them = 1 - viewer;
    let mut state = State::new_game(&seen.start);
    // A clock of changes: when each of their live cards left the pool (`born`), and when
    // each known card went into it (`pool`, by name). A card seen coming out can only be a
    // pool card that went in before it left the pool.
    let mut clock = 0u64;
    let mut born: BTreeMap<Id, u64> = BTreeMap::new();
    let mut pool: Vec<(String, u64)> = Vec::new();
    let mut most: BTreeMap<String, u32> = BTreeMap::new();
    let path = node.map(|n| seen.path_to(n)).unwrap_or_default();
    for i in path {
        let action = &seen.nodes[i].action;
        begin_action(&mut state, i, action)?;
        let face_down = face_down_now(&state);
        for (c, change) in action.changes.iter().enumerate() {
            clock += 1;
            let before: BTreeMap<Id, Option<Print>> = state
                .cards
                .iter()
                .filter(|(_, info)| info.owner == them)
                .map(|(&id, info)| (id, info.card.clone()))
                .collect();
            // Their unknown hand cards are interchangeable (the record picks which one a
            // shown card was), so one shown from their hand left the pool as late as the
            // newest of them.
            let hand = &state.players[them as usize].hand;
            let unknown_in_hand = |id: &Id| state.cards[id].card.is_none();
            let newest_in_hand = hand
                .iter()
                .filter(|id| unknown_in_hand(id))
                .filter_map(|id| born.get(id).copied())
                .max();
            let was_in_hand: Vec<Id> = hand.iter().copied().filter(|id| unknown_in_hand(id)).collect();
            apply_change(&mut state, change, face_down).map_err(|message| RecordError {
                node: Some(i),
                change: Some(c),
                message,
            })?;
            // Known cards that went into the pool.
            for (id, print) in &before {
                if !state.cards.contains_key(id) {
                    born.remove(id);
                    if let Some(print) = print {
                        pool.push((name(print), clock));
                    }
                }
            }
            for (&id, info) in state.cards.iter().filter(|(_, info)| info.owner == them) {
                let was = before.get(&id);
                if was.is_none() {
                    born.insert(id, clock);
                }
                // A card turning known (out of their deck, their hand or face down): one
                // pool card of that name may have been it, so it leaves.
                if let Some(print) = &info.card
                    && was.is_none_or(Option::is_none)
                {
                    let n = name(print);
                    face.insert(n.clone(), print.clone());
                    let mut left = born.get(&id).copied().unwrap_or(0);
                    if was_in_hand.contains(&id) {
                        left = left.max(newest_in_hand.unwrap_or(0));
                    }
                    if let Some(k) = pool.iter().position(|(p, at)| *p == n && *at < left) {
                        pool.remove(k);
                    }
                }
            }
        }
        finish_action(&mut state, i, action)?;
        let mut now: BTreeMap<String, u32> = BTreeMap::new();
        let known = state.cards.values().filter(|info| info.owner == them);
        let known = known.filter_map(|info| info.card.as_deref()).map(name);
        for n in known.chain(pool.iter().map(|(n, _)| n.clone())) {
            *now.entry(n).or_default() += 1;
        }
        for (n, count) in now {
            let m = most.entry(n).or_default();
            *m = (*m).max(count);
        }
    }
    let mut in_deck_or_hand: BTreeMap<String, u32> = BTreeMap::new();
    let hand = state.players[them as usize]
        .hand
        .iter()
        .filter_map(|&id| state.print_of(id))
        .map(name);
    for n in hand.chain(pool.into_iter().map(|(n, _)| n)) {
        *in_deck_or_hand.entry(n).or_default() += 1;
    }
    let shown = |counts: BTreeMap<String, u32>| -> Contents {
        counts
            .into_iter()
            .map(|(n, count)| (face.get(&n).cloned().unwrap_or(n), count))
            .collect()
    };
    Ok(OpponentDeck {
        in_deck_or_hand: shown(in_deck_or_hand),
        seen_this_game: shown(most),
    })
}
