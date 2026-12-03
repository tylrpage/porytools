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
use super::super::record::{Contents, Id, Player, Print, Record, RecordError, Viewer};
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

/// Before the player's first deck search, how likely each count of a print is to be among
/// their unknown prizes (`docs/engine.md`, "Exact after seen cards go back in"): a split of
/// the prizes (how many of each print) weighs the product of its prints' weights. A print
/// listed here has `weights[k]` for k prized (k up to the unknown prizes); any other print's
/// weights are even, n choose k for its n unseen copies. Only prints the player saw go back
/// into the deck are listed. Each list is scaled to a largest weight of 1.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PrizeWeights(pub Vec<(Print, Vec<f64>)>);

/// `player`'s own deck as they knew it at `node`, with the prizes' weights; `None` when the
/// record doesn't know their decklist. `truth` is the record folded at `node`.
pub(super) fn own_deck(
    record: &Record,
    truth: &State,
    node: Option<usize>,
    player: Player,
) -> Result<Option<(OwnDeck, PrizeWeights)>, RecordError> {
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
    let (seen, known, weights) = walk(seen_record, decklist, node, player)?;
    if has_seen_deck(&seen, player, seen.turn) {
        return Ok(Some((
            after_deck_search(decklist, &seen, truth, player),
            PrizeWeights::default(),
        )));
    }
    let me = &seen.players[player as usize];
    let unseen = pool_and_prizes(decklist, &seen, player);
    let in_order = |counts: &BTreeMap<&str, u32>| in_decklist_order(decklist, counts);
    let unknown_prizes = me.prizes.len() as u32;
    if unknown_prizes == 0 {
        // No prizes set yet: the pool is known.
        let own = OwnDeck {
            known_in_deck: in_order(&unseen),
            ..OwnDeck::default()
        };
        return Ok(Some((own, PrizeWeights::default())));
    }
    let mut in_deck: BTreeMap<&str, u32> = BTreeMap::new();
    for (print, n) in &unseen {
        let k = known.get(*print).copied().unwrap_or(0).min(*n);
        in_deck.insert(print, k);
    }
    let either: BTreeMap<&str, u32> = unseen.iter().map(|(p, n)| (*p, n - in_deck[p])).collect();
    let known_count: u32 = in_deck.values().sum();
    let own = OwnDeck {
        known_in_deck: in_order(&in_deck),
        not_seen_yet: in_order(&either),
        unnamed_prizes: 0,
        split_deck: me.deck.count.saturating_sub(known_count),
        split_prizes: unknown_prizes,
    };
    Ok(Some((own, weights)))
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
/// card leaving unseen. A certain lower bound, never a guess. Alongside, the prizes' weights
/// (`PrizeWeights`), exact.
fn walk(
    record: &Record,
    decklist: &Contents,
    node: Option<usize>,
    player: Player,
) -> Result<(State, BTreeMap<Print, u32>, PrizeWeights), RecordError> {
    let mut state = State::new_game(&record.start);
    let mut known: BTreeMap<Print, u32> = BTreeMap::new();
    let mut weights = Weights::default();
    let mut prizes_set = false;
    let path = node.map(|n| record.path_to(n)).unwrap_or_default();
    for i in path {
        let action = &record.nodes[i].action;
        begin_action(&mut state, i, action)?;
        let face_down = face_down_now(&state);
        for (c, change) in action.changes.iter().enumerate() {
            let prizes_before = state.players[player as usize].prizes.clone();
            if prizes_set {
                count(&state, &change.kind, player, &mut known);
                weights.before(&state, &change.kind, player, decklist);
            }
            apply_change(&mut state, change, face_down).map_err(|message| RecordError {
                node: Some(i),
                change: Some(c),
                message,
            })?;
            if prizes_set {
                weights.after(&state, &prizes_before, player);
            }
        }
        finish_action(&mut state, i, action)?;
        if matches!(action.kind, ActionKind::SetPrizes { player: p } if p == player) {
            prizes_set = true;
        }
    }
    let prizes = state.players[player as usize].prizes.len();
    Ok((state, known, weights.done(prizes)))
}

/// The prizes' weights as the walk goes: each print's that went back into the deck, and the
/// prizes that left with their print not yet seen.
#[derive(Default)]
struct Weights {
    uneven: BTreeMap<Print, Vec<f64>>,
    left_prizes: Vec<Id>,
}

impl Weights {
    /// A change's effect, read from the state before it. A card going into the deck pool
    /// leaves its print's weights as they were, while its unseen copies grow: so they're
    /// listed from then. A card drawn from the pool weighs each count k of its print prized by
    /// the unseen copies in the deck then (n − k).
    fn before(&mut self, state: &State, change: &ChangeKind, player: Player, decklist: &Contents) {
        let me = &state.players[player as usize];
        let prizes = me.prizes.len();
        let print_of = |id: &Id| {
            state
                .cards
                .get(id)
                .filter(|i| i.owner == player)
                .and_then(|i| i.card.clone())
        };
        let put_in: Vec<Print> = match change {
            ChangeKind::ToDeck {
                cards,
                pos: DeckPos::Pool,
            } => cards.iter().filter_map(print_of).collect(),
            ChangeKind::Shuffle { player: p } if *p == player => me
                .deck
                .top
                .iter()
                .chain(&me.deck.bottom)
                .filter_map(print_of)
                .collect(),
            _ => Vec::new(),
        };
        if !put_in.is_empty() {
            let unseen = pool_and_prizes(decklist, state, player);
            for print in put_in {
                let n = unseen.get(print.as_str()).copied().unwrap_or(0);
                self.uneven
                    .entry(print)
                    .or_insert_with(|| (0..=prizes as u32).map(|k| choose(n, k)).collect());
            }
        }
        if let ChangeKind::Draw { player: p, cards } | ChangeKind::FromDeck { player: p, cards, .. } = change
            && *p == player
        {
            let mut unseen = None;
            for card in cards.iter().filter(|c| !state.cards.contains_key(&c.id)) {
                let Some(weights) = card.card.as_ref().and_then(|p| self.uneven.get_mut(p)) else {
                    continue;
                };
                let unseen = unseen.get_or_insert_with(|| pool_and_prizes(decklist, state, player));
                let print = card.card.as_deref().unwrap_or_default();
                let Some(n) = unseen.get_mut(print) else {
                    continue;
                };
                for (k, w) in weights.iter_mut().enumerate() {
                    *w *= n.saturating_sub(k as u32) as f64;
                }
                *n = n.saturating_sub(1);
                scale(weights);
            }
        }
    }

    /// After a change: a prize that left, once its print is seen, weighs each count k of its
    /// print prized by k, and the prizes left hold one fewer (k − 1).
    fn after(&mut self, state: &State, prizes_before: &[Id], player: Player) {
        let prizes = &state.players[player as usize].prizes;
        self.left_prizes
            .extend(prizes_before.iter().filter(|id| !prizes.contains(id)));
        self.left_prizes.retain(|id| {
            let Some(print) = state.print_of(*id) else {
                return true;
            };
            if let Some(weights) = self.uneven.get_mut(print) {
                *weights = (1..weights.len()).map(|k| weights[k] * k as f64).collect();
                scale(weights);
            }
            false
        });
    }

    fn done(self, prizes: usize) -> PrizeWeights {
        PrizeWeights(
            self.uneven
                .into_iter()
                .map(|(print, mut weights)| {
                    weights.resize(prizes + 1, 0.0);
                    (print, weights)
                })
                .collect(),
        )
    }
}

/// Scales the weights to a largest of 1 (left as they are when all are 0).
fn scale(weights: &mut [f64]) {
    let max = weights.iter().copied().fold(0.0, f64::max);
    if max > 0.0 {
        weights.iter_mut().for_each(|w| *w /= max);
    }
}

/// n choose k.
fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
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
