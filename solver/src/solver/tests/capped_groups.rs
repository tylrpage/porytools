//! Capped chance groups (ticket M6 23, `docs/solver.md`, "Capped chance groups"): a chance
//! step's outcomes grouped by the capped counts the goal and its outs can tell apart, one
//! representative searched per group, its value the group's only when it provably is (the
//! ceiling is 0 there, or a sure line reads only grouped cards). The plain search and the
//! closed form are the references (the plain search through the small boards' kept odds).

use super::inert::run;
use super::small_boards::{board, fighting_gongs_prizes_chance, kept_odds, rule_test_with, search};
use super::*;

/// All speed-ups, without capped groups.
const WITHOUT: SpeedUps = SpeedUps {
    capped_groups: false,
    ..SpeedUps::ALL
};

/// For the player's draws: sure-out groups (M6 34) value them in place of line reuse, so
/// line reuse is measured with them off on both sides.
const DRAWS_WITH: SpeedUps = SpeedUps {
    sure_out_groups: false,
    ..SpeedUps::ALL
};
const DRAWS_WITHOUT: SpeedUps = SpeedUps {
    capped_groups: false,
    ..DRAWS_WITH
};

fn choose(n: u64, k: u64) -> f64 {
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

#[test]
fn fighting_gongs_prizes_chance_is_searched_in_two_groups() {
    // Fighting Gong is your first look at your deck, so its search opens with which 6 of the
    // 19 unseen cards are prized: every set of prints (7 prints) is an outcome. For "Riolu in
    // hand" only two groups matter: a Riolu left in the deck (Fighting Gong takes it) or all
    // 3 prized (nothing can get one).
    // The hand's Stage 1s have nothing to evolve, so the plain search stays small.
    let s = fighting_gongs_prizes_chance();
    let goal = in_hand(RIOLU, 1);
    // The 19 unseen cards: all 3 Riolu prized with 3 of the other 16.
    let closed_form = 1.0 - choose(16, 3) / choose(19, 6);
    let (plain, _) = run(s.record(), &goal, SpeedUps::NONE);
    let (on, with) = run(s.record(), &goal, SpeedUps::ALL);
    let (off, without) = run(s.record(), &goal, WITHOUT);
    assert!(close(plain, closed_form), "plain {plain} vs {closed_form}");
    assert!(close(on, closed_form), "on {on} vs {closed_form}");
    assert!(close(off, closed_form), "off {off} vs {closed_form}");
    // Without groups, every set of prints is searched (hundreds); with them, two.
    assert!(without.positions > 100, "{} positions without", without.positions);
    assert!(
        with.positions < 12,
        "{} positions with capped groups",
        with.positions
    );
}

#[test]
fn a_sure_line_through_a_later_draw_splits_its_group() {
    // "Hariyama in hand", with Solrock and Lunatone in play. Fighting Gong opens the Prizes
    // chance and takes a Basic Fighting Energy from the deck (thinning it), then Lunar Cycle
    // discards the one in hand to draw 3 of the 4 left. With 2 Hariyama among them that is
    // sure; with 1 it isn't, yet both leave "at least 1 Hariyama and 1 Fighting" in the deck.
    // The line reads the deck again through the draw, so the group splits.
    // The fillers are Mega Lucario ex, which can't be played with no Riolu in play.
    let board = board("Lunar Cycle after Fighting Gong");
    let goal = ["Hariyama"];
    let plain = kept_odds(board.name, &goal);
    let (on, _) = search(board, &goal, SpeedUps::ALL);
    let (off, _) = search(board, &goal, WITHOUT);
    assert!(plain > 0.0 && plain < 1.0, "plain {plain}");
    assert!(close(on, plain), "on {on} vs plain {plain}");
    assert!(close(off, plain), "off {off} vs plain {plain}");
}

#[test]
fn lillies_draw_is_searched_in_groups() {
    // "Riolu in hand" after Fighting Gong found nothing (the first deck search: the prizes are
    // known). Lillie's Determination shuffles the hand in and draws 8: a Riolu drawn holds, a
    // Fighting Gong drawn with a Riolu left in the deck takes it, else nothing can. The draws
    // also differ in the other cards drawn, which no line needs: Solrock and Meowth ex (not
    // inert, so each a class of its own), the Energy and Hariyama.
    let (with, without) = rule_test_with("Lillie's draw", &["Riolu"], DRAWS_WITH, DRAWS_WITHOUT);
    assert!(
        with * 2 < without,
        "{with} positions with capped groups vs {without} without"
    );
}

#[test]
fn a_drawn_ultra_balls_discards_are_checked_in_each_outcome() {
    // As above, with Ultra Ball (discard 2 other cards: a Pokémon) in the deck too. Its sure
    // line discards two of the other cards drawn, which differ between outcomes: each outcome
    // is checked by line reuse (the line tried in it), and the odds stay the plain search's.
    let (with, without) = rule_test_with(
        "Lillie's draw with Ultra Ball",
        &["Riolu"],
        DRAWS_WITH,
        DRAWS_WITHOUT,
    );
    assert!(
        with * 2 < without,
        "{with} positions with capped groups vs {without} without"
    );
}
