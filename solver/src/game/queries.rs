//! Queries: derived facts over the state and its history (`docs/game-format.md`, "State and
//! query registry"). Nothing here is stored; each function reads the table and the history.

use std::collections::BTreeMap;

use super::action::{ActionKind, ChangeKind, Zone};
use super::record::{Id, Player};
use super::state::State;

/// Whether `player` has looked at their whole deck by the end of global turn `turn` (any
/// `lookAtDeck` of theirs so far). From then on they know which cards are prized.
pub fn has_seen_deck(state: &State, player: Player, turn: u32) -> bool {
    state
        .history
        .iter()
        .take_while(|step| step.turn <= turn)
        .flat_map(|step| &step.action.changes)
        .any(|c| matches!(&c.kind, ChangeKind::LookAtDeck { player: p, .. } if *p == player))
}

/// The Pokémon in play (by their bottom card) that used their Ability this turn. A Pokémon
/// that evolved or left play since is a new Pokémon, which may use its Ability again.
pub fn abilities_used_this_turn(state: &State) -> Vec<Id> {
    let turn: Vec<_> = state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .collect();
    let mut used = Vec::new();
    for pk in state.players.iter().flat_map(|p| p.active.iter().chain(&p.bench)) {
        let ours = |id: &Id| pk.stack.contains(id);
        // Newest first: the first thing found decides.
        for step in &turn {
            // Its own Ability first: the Ability may move cards of it.
            if matches!(&step.action.kind, ActionKind::UseAbility { pokemon, .. } if ours(pokemon)) {
                used.push(pk.stack[0]);
                break;
            }
            // A card of it moved anywhere but around play, or a card evolved onto it.
            let renewed = step.action.changes.iter().any(|c| match &c.kind {
                ChangeKind::Move { cards, to } => match to.zone {
                    Zone::Stack { on } => ours(&on) || cards.iter().any(ours),
                    Zone::Active | Zone::Bench => false,
                    _ => cards.iter().any(ours),
                },
                ChangeKind::ToDeck { cards, .. } => cards.iter().any(ours),
                _ => false,
            });
            if renewed {
                break;
            }
        }
    }
    used
}

/// Every Ability use this turn, oldest first: the player, and the card that used it (the
/// Pokémon's top card then, even if it evolved or left play since). For limits on the
/// player rather than the Pokémon ("You can't use more than 1 Lunar Cycle Ability each
/// turn").
pub fn ability_uses_this_turn(state: &State) -> Vec<(Player, Id)> {
    // Each card of a Pokémon in play → its top card, kept up to date through the evolutions.
    let mut top: BTreeMap<Id, Id> = BTreeMap::new();
    let mut uses = Vec::new();
    for step in &state.history {
        match &step.action.kind {
            ActionKind::Evolve { card, onto, .. } => {
                let old = *top.get(onto).unwrap_or(onto);
                for t in top.values_mut() {
                    if *t == old {
                        *t = *card;
                    }
                }
                top.insert(old, *card);
                top.insert(*card, *card);
            }
            ActionKind::UseAbility { player, pokemon } if step.turn == state.turn => {
                uses.push((*player, *top.get(pokemon).unwrap_or(pokemon)));
            }
            _ => {}
        }
    }
    uses
}

/// Whether the player has attached an Energy from their hand this turn (the once-per-turn
/// attachment, an `attachEnergy` action). Energy attached by effects doesn't count.
pub fn energy_attached_this_turn(state: &State, player: Player) -> bool {
    state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .any(|step| matches!(step.action.kind, ActionKind::AttachEnergy { player: p, .. } if p == player))
}

/// How many Pokémon fit on the player's Bench: 5 by the rules. Effects that change it (Area
/// Zero Underdepths) come with their cards.
pub fn bench_limit(_state: &State, _player: Player) -> usize {
    5
}
