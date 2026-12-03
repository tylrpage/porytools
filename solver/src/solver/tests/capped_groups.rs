//! Capped chance groups (ticket M6 23, `docs/solver.md`, "Capped chance groups"): a chance
//! step's outcomes grouped by the capped counts the goal and its outs can tell apart, one
//! representative searched per group, its value the group's only when it provably is (the
//! ceiling is 0 there, or a sure line reads only grouped cards). The plain search and the
//! closed form are the references.

use crate::cards::testing::your_turn_1_going_second;

use super::inert::{LUNATONE, SOLROCK, contents, run};
use super::*;

const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon

/// All speed-ups, without capped groups.
const WITHOUT: SpeedUps = SpeedUps {
    capped_groups: false,
    ..SpeedUps::ALL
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
    let deck = contents(&[
        (RIOLU, 3),
        (HARIYAMA, 4),
        (MEGA_LUCARIO_EX, 3),
        (FIGHTING, 4),
        (BLANK_ITEM, 4),
        (BLANK_SUPPORTER, 4),
        (SOLROCK, 3),
        (FIGHTING_GONG, 2),
    ]);
    let hand = [
        SOLROCK,
        FIGHTING_GONG,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
    ];
    let prizes = [
        FIGHTING,
        FIGHTING,
        BLANK_ITEM,
        BLANK_SUPPORTER,
        SOLROCK,
        MEGA_LUCARIO_EX,
    ];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, HARIYAMA);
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
    // The line reads the deck again through the draw, so the group splits. (The Lunatone left
    // in the deck makes Lunar Cycle an out, so the Energy it needs is a tracked print.)
    // The fillers are Mega Lucario ex, which can't be played with no Riolu in play.
    let deck = contents(&[
        (SOLROCK, 1),
        (LUNATONE, 2),
        (FIGHTING_GONG, 1),
        (FIGHTING, 3),
        (MEGA_LUCARIO_EX, 9),
        (HARIYAMA, 3),
    ]);
    let hand = [
        SOLROCK,
        LUNATONE,
        FIGHTING_GONG,
        FIGHTING,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
    ];
    let prizes = [
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        HARIYAMA,
        FIGHTING,
    ];
    let s = your_turn_1_going_second(deck, &hand, 1, &prizes, MEGA_LUCARIO_EX);
    let goal = in_hand(HARIYAMA, 1);
    let (plain, _) = run(s.record(), &goal, SpeedUps::NONE);
    let (on, _) = run(s.record(), &goal, SpeedUps::ALL);
    let (off, _) = run(s.record(), &goal, WITHOUT);
    assert!(plain > 0.0 && plain < 1.0, "plain {plain}");
    assert!(close(on, plain), "on {on} vs plain {plain}");
    assert!(close(off, plain), "off {off} vs plain {plain}");
}
