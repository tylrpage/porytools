//! A player's own deck and prize lists (M5 02): the prize candidates query
//! (`docs/game-format.md`, registry). **Not seen yet**: before the player's first deck
//! search, every card that could still be a prize, in the deck or the prizes. **Known in your
//! deck**: before it, cards that must be in the deck pool and can't be prizes, since the
//! player saw them go in after the prizes were set; from it, the whole pool, plus any prizes
//! the record never names (a Live import): the player saw them, the record can't say which
//! cards they are, so like the solver it counts them as available.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::super::action::{ActionKind, ChangeKind, DeckPos};
use super::super::fold::{apply_change, begin_action, face_down_now, finish_action};
use super::super::project::project;
use super::super::queries::has_seen_deck;
use super::super::record::{Contents, Player, Print, Record, RecordError, Viewer};
use super::super::state::State;

/// The player's deck pool and prizes as they knew them. Known top and bottom cards are
/// outside both groups (the deck's `top` and `bottom`).
#[derive(Serialize, Deserialize, TS, Clone, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OwnDeck {
    /// Cards that must be in the deck pool. From the first deck search: the whole pool,
    /// plus the prizes the record doesn't know (`unnamed_prizes` of them).
    pub known_in_deck: Contents,
    /// Before their first deck search: cards in the deck pool or the prizes, the player
    /// can't tell which. Empty from the search on.
    pub not_seen_yet: Contents,
    /// From their first deck search: how many prizes the record doesn't know (left unknown
    /// in a Live import), counted in `known_in_deck`.
    pub unnamed_prizes: u32,
    /// How many of Not seen yet are in the deck pool ("41 in your deck").
    pub split_deck: u32,
    /// How many of them are prizes ("6 in your prizes").
    pub split_prizes: u32,
}

/// `player`'s own deck as they knew it at `node`; `None` when the record doesn't know
/// their decklist. `truth` is the record folded at `node`.
pub(super) fn own_deck(
    record: &Record,
    truth: &State,
    node: Option<usize>,
    player: Player,
) -> Result<Option<OwnDeck>, RecordError> {
    let Some(decklist) = &record.start.players[player as usize].deck.contents else {
        return Ok(None);
    };
    let projected;
    let seen_record = match record.viewpoint {
        Viewer::All => {
            projected = project(record, player)?;
            &projected
        }
        _ => record,
    };
    let (seen, known) = walk(seen_record, node, player)?;
    if has_seen_deck(&seen, player, seen.turn) {
        return Ok(Some(after_deck_search(decklist, &seen, truth, player)));
    }
    let me = &seen.players[player as usize];
    let unseen = pool_and_prizes(decklist, &seen, player);
    let in_order = |counts: &BTreeMap<&str, u32>| in_decklist_order(decklist, counts);
    let unknown_prizes = me.prizes.len() as u32;
    if unknown_prizes == 0 {
        // No prizes set yet: the pool is known.
        return Ok(Some(OwnDeck {
            known_in_deck: in_order(&unseen),
            ..OwnDeck::default()
        }));
    }
    let mut in_deck: BTreeMap<&str, u32> = BTreeMap::new();
    for (print, n) in &unseen {
        let k = known.get(*print).copied().unwrap_or(0).min(*n);
        in_deck.insert(print, k);
    }
    let either: BTreeMap<&str, u32> = unseen.iter().map(|(p, n)| (*p, n - in_deck[p])).collect();
    let known_count: u32 = in_deck.values().sum();
    Ok(Some(OwnDeck {
        known_in_deck: in_order(&in_deck),
        not_seen_yet: in_order(&either),
        unnamed_prizes: 0,
        split_deck: me.deck.count.saturating_sub(known_count),
        split_prizes: unknown_prizes,
    }))
}

/// The deck pool and prizes together: the decklist less every other card of theirs they know
/// (a Live import knows the filled-in prizes; they don't count as known here).
fn pool_and_prizes<'d>(decklist: &'d Contents, seen: &State, player: Player) -> BTreeMap<&'d str, u32> {
    let me = &seen.players[player as usize];
    let mut unseen: BTreeMap<&str, u32> = BTreeMap::new();
    for (print, n) in decklist {
        *unseen.entry(print).or_default() += n;
    }
    for (id, info) in &seen.cards {
        if info.owner != player || me.prizes.contains(id) {
            continue;
        }
        if let Some(n) = info.card.as_deref().and_then(|p| unseen.get_mut(p)) {
            *n = n.saturating_sub(1);
        }
    }
    unseen
}

fn in_decklist_order(decklist: &Contents, counts: &BTreeMap<&str, u32>) -> Contents {
    let mut out: Contents = Vec::new();
    for (print, _) in decklist {
        if out.iter().any(|(p, _)| p == print) {
            continue;
        }
        match counts.get(print.as_str()) {
            Some(&n) if n > 0 => out.push((print.clone(), n)),
            _ => {}
        }
    }
    out
}

/// The player's own deck once they've looked at it (`seen`: the state as they saw it, `truth`:
/// as the record holds it). They knew their prizes, as far as the record knows them: those
/// leave the pool-or-prizes cards, and the pool is known. Prizes the record doesn't name (a
/// Live import with prizes left unknown) stay in it: the player saw them, and the record
/// can't say which they are. Only the state is read, so the engine can ask without a fold.
pub(crate) fn after_deck_search(decklist: &Contents, seen: &State, truth: &State, player: Player) -> OwnDeck {
    let mut unseen = pool_and_prizes(decklist, seen, player);
    let mut unknown_prizes = 0;
    for &id in &seen.players[player as usize].prizes {
        match truth.print_of(id).and_then(|p| unseen.get_mut(p)) {
            Some(n) => *n = n.saturating_sub(1),
            None => unknown_prizes += 1,
        }
    }
    OwnDeck {
        known_in_deck: in_decklist_order(decklist, &unseen),
        unnamed_prizes: unknown_prizes,
        ..OwnDeck::default()
    }
}

/// Folds the player's view of the record to `node`, counting per print the cards they saw
/// go into their deck pool since their prizes were set, less one for each card of that print
/// they saw leave the pool (it may have been the known one), and one of every print for a
/// card leaving unseen. A certain lower bound, never a guess.
fn walk(
    record: &Record,
    node: Option<usize>,
    player: Player,
) -> Result<(State, BTreeMap<Print, u32>), RecordError> {
    let mut state = State::new_game(&record.start);
    let mut known: BTreeMap<Print, u32> = BTreeMap::new();
    let mut prizes_set = false;
    let path = node.map(|n| record.path_to(n)).unwrap_or_default();
    for i in path {
        let action = &record.nodes[i].action;
        begin_action(&mut state, i, action)?;
        let face_down = face_down_now(&state);
        for (c, change) in action.changes.iter().enumerate() {
            if prizes_set {
                count(&state, &change.kind, player, &mut known);
            }
            apply_change(&mut state, change, face_down).map_err(|message| RecordError {
                node: Some(i),
                change: Some(c),
                message,
            })?;
        }
        finish_action(&mut state, i, action)?;
        if matches!(action.kind, ActionKind::SetPrizes { player: p } if p == player) {
            prizes_set = true;
        }
    }
    Ok((state, known))
}

/// One change's effect on the known-in-deck counts, read from the state before it.
fn count(state: &State, change: &ChangeKind, player: Player, known: &mut BTreeMap<Print, u32>) {
    let mut put_in = |id| {
        let info = state.cards.get(id);
        if let Some(print) = info.filter(|i| i.owner == player).and_then(|i| i.card.clone()) {
            *known.entry(print).or_default() += 1;
        }
    };
    match change {
        ChangeKind::ToDeck {
            cards,
            pos: DeckPos::Pool,
        } => cards.iter().for_each(&mut put_in),
        ChangeKind::Shuffle { player: p } if *p == player => {
            let deck = &state.players[player as usize].deck;
            deck.top.iter().chain(&deck.bottom).for_each(put_in);
        }
        ChangeKind::Draw { player: p, cards } | ChangeKind::FromDeck { player: p, cards, .. }
            if *p == player =>
        {
            // A card already live is a known top or bottom card, not from the pool.
            for card in cards.iter().filter(|c| !state.cards.contains_key(&c.id)) {
                match &card.card {
                    Some(print) => {
                        if let Some(n) = known.get_mut(print) {
                            *n = n.saturating_sub(1);
                        }
                    }
                    None => known.values_mut().for_each(|n| *n = n.saturating_sub(1)),
                }
            }
        }
        _ => {}
    }
}
