//! Queries: derived facts over the state and its history (`docs/game-format.md`, "State and
//! query registry"). Nothing here is stored; each function reads the table and the history.

use super::action::ChangeKind;
use super::record::Player;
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
