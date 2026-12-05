//! The goal's outs (ticket M6 22, `docs/solver.md`, "Outs and goal-aware chance steps") on a
//! real node, through the solver's seam: goal + record + node → the outs and the cards they
//! require. Expected values from the cards' text.

use porytools_solver::card_data::Cards;
use porytools_solver::solver::{OutKind, OutPlace, Outs, outs};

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

/// The names of the outs in the deck of `kind`, or of every other kind (`None`: no
/// requirement).
fn out_names(cards: &Cards, outs: &Outs, kind: Option<OutKind>) -> Vec<String> {
    let of_kind = |k: OutKind| match kind {
        Some(kind) => k == kind,
        None => k != OutKind::Requirement,
    };
    names(
        cards,
        outs.outs
            .iter()
            .filter(|o| o.place == OutPlace::Deck && of_kind(o.kind))
            .map(|o| o.print.clone()),
    )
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
        out_names(&cards, &outs, None),
        [
            "Fighting Gong",
            "Judge",
            "Lillie's Determination",
            "Poké Pad",
            "Riolu",
            "Ultra Ball"
        ]
    );
    // The Lunatone in play can still use Lunar Cycle after Lillie's: it requires a Basic
    // Fighting Energy to discard, an out of its own kind. Its Solrock is already in play.
    assert_eq!(
        out_names(&cards, &outs, Some(OutKind::Requirement)),
        ["Basic Fighting Energy"]
    );
}

/// Node 44 of the Lucario sample: your turn 4 after the draw, Solrock and Lunatone in play
/// with Lunar Cycle still to use; Ultra Ball, Meowth ex, a second Lunatone, two Boss's Orders,
/// Hariyama, Mega Lucario ex and Premium Power Pro in hand.
const TURN_4: usize = 44;
/// The same turn once the Lunatone has used Lunar Cycle (after Lillie's Determination).
const AFTER_LUNAR_CYCLE: usize = 50;

/// The outs at `place`, each as the page names it: the card's name, an Ability in play as
/// "Lunar Cycle (Lunatone)".
fn listed(cards: &Cards, outs: &Outs, place: OutPlace) -> Vec<String> {
    let mut listed: Vec<String> = outs
        .outs
        .iter()
        .filter(|o| o.place == place)
        .map(|o| {
            let name = &cards.of_print(&o.print).unwrap().name;
            match &o.ability {
                Some(ability) => format!("{ability} ({name})"),
                None => name.clone(),
            }
        })
        .collect();
    listed.sort();
    listed
}

#[test]
fn at_node_44_the_outs_list_lunar_cycle_in_play_and_the_hands_searches() {
    // "Solrock and Riolu in hand" (ticket M6a 17). In play, the Lunatone's Lunar Cycle draws
    // and is still to use (Solrock has no Ability). In the hand, Ultra Ball finds either
    // Pokémon and Meowth ex, benched, finds Lillie's Determination, which draws; the second
    // Lunatone isn't one (Lunar Cycle is one a turn and the Lunatone in play gives it), nor
    // Boss's Orders, Hariyama, Mega Lucario ex or Premium Power Pro.
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    let goal = in_hand_all(&["Solrock", "Riolu"]);
    let outs = outs(&cards, &record, Some(TURN_4), &goal).unwrap();
    assert_eq!(listed(&cards, &outs, OutPlace::Play), ["Lunar Cycle (Lunatone)"]);
    assert_eq!(listed(&cards, &outs, OutPlace::Hand), ["Meowth ex", "Ultra Ball"]);
    assert!(listed(&cards, &outs, OutPlace::Deck).contains(&"Riolu".to_string()));
}

#[test]
fn once_lunar_cycle_is_used_it_and_the_energy_it_discards_leave_the_outs() {
    // The same turn after Lunar Cycle, "Makuhita in hand" (no Riolu or Solrock is left in the
    // deck by then; 2 Makuhita are): Lunar Cycle can't be used again, so it is spent, and so
    // is the Basic Fighting Energy it required (one is still in the hand). Poké Pad in the
    // hand still finds Makuhita.
    let cards = cards();
    let record = import_log(&cards, "mlucario-ceruledge");
    let goal = in_hand_all(&["Makuhita"]);
    let outs = outs(&cards, &record, Some(AFTER_LUNAR_CYCLE), &goal).unwrap();
    assert_eq!(listed(&cards, &outs, OutPlace::Play), Vec::<String>::new());
    let hand = listed(&cards, &outs, OutPlace::Hand);
    assert!(hand.contains(&"Poké Pad".to_string()), "{hand:?}");
    let everywhere: Vec<String> = [OutPlace::Deck, OutPlace::Hand]
        .into_iter()
        .flat_map(|place| listed(&cards, &outs, place))
        .collect();
    assert!(
        !everywhere.contains(&"Basic Fighting Energy".to_string()),
        "{everywhere:?}"
    );
}
