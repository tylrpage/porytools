//! Sure-out groups (ticket M6 34, `docs/solver.md`, "Sure-out groups and the rules before a
//! draw", steps 4 and 5): the player's draw valued from counts of the goal's cards and the
//! searches that find them, one example hand searched per group. The plain search (through
//! the small boards' kept odds) and the closed form are the references.

use super::small_boards::{board, kept_odds, search};
use super::*;

/// All speed-ups, without sure-out groups.
const WITHOUT: SpeedUps = SpeedUps {
    sure_out_groups: false,
    ..SpeedUps::ALL
};

#[test]
fn lillies_draw_is_valued_by_its_sure_out_groups() {
    // "Riolu and Solrock in hand". The turn's Energy attached first (thinning), Lillie's
    // Determination draws 8 of 17: 1 Riolu, 1 Solrock, 3 searches (Poké Pad, Fighting Gong,
    // Ultra Ball; each finds either) and 12 others. The hand is covered when the searches
    // drawn are at least the goal cards not drawn (Ultra Ball's two discards always fit in 8
    // cards). By hand, over r Riolu, s Solrock and k searches drawn:
    // Σ_{k ≥ 2−r−s} C(1,r)·C(1,s)·C(3,k)·C(12, 8−r−s−k) / C(17,8) = 19,855 / 24,310.
    let closed_form = 19_855.0 / 24_310.0;
    let b = board("Lillie's with Pad, Gong and Ultra Ball");
    let goal = ["Riolu", "Solrock"];
    let plain = kept_odds(b.name, &goal);
    assert!(close(plain, closed_form), "plain {plain} vs {closed_form}");
    let (on, with) = search(b, &goal, SpeedUps::ALL);
    let (off, without) = search(b, &goal, WITHOUT);
    assert!(close(on, plain), "on {on} vs plain {plain}");
    assert!(close(off, plain), "off {off} vs plain {plain}");
    // The groups: covered, both drawn; one drawn and a search (2); two searches; not
    // covered, one drawn and no search (2), no goal card and one search (3, one for each
    // print: groups that aren't covered count each tracked print), nothing. 10 groups, a few
    // positions each, where the hands are hundreds.
    assert!(
        with.positions <= 10 * 8,
        "{} positions with sure-out groups ({} without)",
        with.positions,
        without.positions
    );
}
