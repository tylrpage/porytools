//! The goal's outs (ticket M6 22, `docs/solver.md`, "Outs and goal-aware chance steps") on a
//! real node, through the solver's seam: goal + record + node → the outs and the cards they
//! need. Expected values from the cards' text.

use porytools_solver::card_data::Cards;
use porytools_solver::solver::{Outs, outs};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

/// Node 26 of the Lucario sample as the replay counts them (from 1): your turn 1 going second,
/// Solrock and Lunatone in play, Lillie's Determination, Fighting Gong and Meowth ex in hand.
const BEFORE_LILLIES: usize = 25;

fn names(cards: &Cards, prints: impl Iterator<Item = String>) -> Vec<String> {
    let mut names: Vec<String> = prints.map(|p| cards.of_print(&p).unwrap().name.clone()).collect();
    names.sort();
    names.dedup();
    names
}

fn out_names(cards: &Cards, outs: &Outs) -> Vec<String> {
    names(cards, outs.outs.iter().map(|o| o.print.clone()))
}

#[test]
fn at_node_26_riolus_outs_are_the_cards_that_find_or_draw_it() {
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    let outs = outs(&cards, &record, Some(BEFORE_LILLIES), &in_hand_all(&["Riolu"])).unwrap();
    // Riolu itself; Ultra Ball (any Pokémon), Poké Pad (no Rule Box) and Fighting Gong (a
    // Basic Fighting Pokémon) find it; Lillie's Determination and Judge draw while no
    // Supporter is played. Meowth ex would find Lillie's, an out, but the deck's only copy is in hand.
    // Lunatone isn't one: the one in play gives Lunar Cycle, one a turn (M6 33, owner).
    assert_eq!(
        out_names(&cards, &outs),
        [
            "Fighting Gong",
            "Judge",
            "Lillie's Determination",
            "Poké Pad",
            "Riolu",
            "Ultra Ball"
        ]
    );
    // The Lunatone in play can still use Lunar Cycle after Lillie's: it needs a Basic
    // Fighting Energy to discard. Its Solrock is already in play.
    assert_eq!(
        names(&cards, outs.needed.iter().cloned()),
        ["Basic Fighting Energy"]
    );
}
