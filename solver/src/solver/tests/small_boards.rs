//! The small boards (ticket M6 35): a shared set of boards and goals built for variety, with
//! the plain search's odds kept in a committed list (`KEPT`). A speed-up's tests check
//! against the list in seconds; the plain search runs only when the list is rewritten (after
//! an engine or card-file change, and at a milestone's end, with the wide run):
//! `cargo test --release --lib rewrite_the_small_boards_kept_odds -- --ignored --nocapture`.

use serde::{Deserialize, Serialize};

use crate::cards::testing::{your_turn_1, your_turn_1_going_second};
use crate::engine::Session;

use super::super::{SearchStats, odds_within};
use super::inert::{LUNATONE, MEOWTH_EX, PSYCHIC, SOLROCK, contents, play_first};
use super::*;

const FIGHTING_GONG: &str = "ASC-187"; // Item: a Basic Fighting Energy or Basic Fighting Pokémon
const LILLIES_DETERMINATION: &str = "MEG-119"; // Supporter: shuffle your hand in, draw 6 (8 with 6 prizes)

/// The kept list, relative to the crate.
const KEPT: &str = "tests/fixtures/small-boards-reference.json";

/// Each check gives up past this many positions: every kept goal is well within it with the
/// speed-ups, and a speed-up that stops helping fails here rather than hanging.
const BUDGET: u64 = 200_000;

/// A small board: how it's built, and its goals (each a list of names, all in hand).
pub(super) struct Board {
    pub name: &'static str,
    pub build: fn() -> Session<'static>,
    pub goals: &'static [&'static [&'static str]],
}

/// Every name in hand.
pub(super) fn all_in_hand(names: &[&str]) -> Goal {
    Goal::And {
        parts: names
            .iter()
            .map(|n| Goal::InHand {
                cards: CardGroup {
                    names: vec![n.to_string()],
                    prints: Vec::new(),
                },
                at_least: 1,
            })
            .collect(),
    }
}

/// Riolu Active; Ultra Ball, Poké Pad, 3 Hariyama and Makuhita in hand; drew Fighting.
fn tiny_deck_after_the_draw() -> Session<'static> {
    your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING)
}

/// Going second, Fighting Gong is the first look at the deck: its search opens the `Prizes`
/// chance. The hand's Stage 1s have nothing to evolve.
pub(super) fn fighting_gongs_prizes_chance() -> Session<'static> {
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
    your_turn_1_going_second(deck, &hand, 0, &prizes, HARIYAMA)
}

/// Solrock and Lunatone in play: Fighting Gong (the `Prizes` chance) thins a Fighting Energy,
/// then Lunar Cycle discards the one in hand to draw 3. The fillers are Mega Lucario ex,
/// which can't be played with no Riolu in play.
fn lunar_cycle_after_fighting_gong() -> Session<'static> {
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
    your_turn_1_going_second(deck, &hand, 1, &prizes, MEGA_LUCARIO_EX)
}

/// After a Fighting Gong that found nothing (the prizes known): Lillie's Determination in
/// hand draws 8 from a deck with Riolu, Fighting Gong, Solrock, Meowth ex, Lunatone,
/// Hariyama and Energy, and with Ultra Ball too when `ultra_ball`.
fn lillies_after_fighting_gong(ultra_ball: bool) -> Session<'static> {
    let mut list = vec![
        (RIOLU, 3),
        (FIGHTING_GONG, 2),
        (LILLIES_DETERMINATION, 1),
        (SOLROCK, 4),
        (MEOWTH_EX, 2),
        (LUNATONE, 1),
        (HARIYAMA, 4),
        (PSYCHIC, 8),
        (FIGHTING, 4),
    ];
    if ultra_ball {
        list.push((ULTRA_BALL, 2));
    }
    let hand = [
        SOLROCK,
        FIGHTING_GONG,
        LILLIES_DETERMINATION,
        HARIYAMA,
        HARIYAMA,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [LUNATONE, RIOLU, HARIYAMA, PSYCHIC, FIGHTING, SOLROCK];
    let mut s = your_turn_1_going_second(contents(&list), &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, FIGHTING_GONG);
    s
}

fn lillies_draw() -> Session<'static> {
    lillies_after_fighting_gong(false)
}

fn lillies_draw_with_ultra_ball() -> Session<'static> {
    lillies_after_fighting_gong(true)
}

/// Going second, after a Poké Pad that found nothing: Lillie's Determination and two Damage
/// Items (supported and harmless here, so played to thin before the shuffle) in hand, searches
/// (Ultra Ball among them), more Damage Items and a blank Supporter in the deck.
fn damage_items_before_lillies() -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 2),
        (MAKUHITA, 2),
        (HARIYAMA, 2),
        (FIGHTING, 12),
        (LILLIES_DETERMINATION, 2),
        (BLANK_SUPPORTER, 1),
        (DAMAGE_ITEM, 4),
        (POKE_PAD, 2),
        (ULTRA_BALL, 2),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        LILLIES_DETERMINATION,
        FIGHTING,
        DAMAGE_ITEM,
        DAMAGE_ITEM,
        HARIYAMA,
    ];
    let prizes = [
        MAKUHITA,
        FIGHTING,
        BLANK_SUPPORTER,
        DAMAGE_ITEM,
        LILLIES_DETERMINATION,
        FIGHTING,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    s
}

/// Going second, after a Poké Pad that found nothing: the test-only kit in hand (a Supporter
/// that draws until 6, one that shuffles the hand in and draws 4, an Item that only changes
/// damage, one with an unclassified effect), and more of it in the deck.
fn kit_cards() -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 3),
        (MAKUHITA, 2),
        (FIGHTING, 14),
        (HAND_SIZE_SUPPORTER, 2),
        (DRAW_4_SUPPORTER, 2),
        (DAMAGE_ITEM, 2),
        (UNCLASSIFIED_ITEM, 2),
        (POKE_PAD, 3),
    ]);
    let hand = [
        RIOLU,
        POKE_PAD,
        HAND_SIZE_SUPPORTER,
        DRAW_4_SUPPORTER,
        DAMAGE_ITEM,
        UNCLASSIFIED_ITEM,
        FIGHTING,
    ];
    let prizes = [
        MAKUHITA,
        FIGHTING,
        FIGHTING,
        POKE_PAD,
        DAMAGE_ITEM,
        HAND_SIZE_SUPPORTER,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    s
}

/// Going second, after a Poké Pad that found nothing: two Supporters that shuffle the hand in
/// and draw, Lillie's Determination (8 with 6 prizes) and the test-only Draw 4 Supporter,
/// both in hand when `in_hand`, else Meowth ex in hand to search for one.
fn lillies_or_draw_4(in_hand: bool) -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 2),
        (MAKUHITA, 3),
        (FIGHTING, 10),
        (LILLIES_DETERMINATION, 2),
        (DRAW_4_SUPPORTER, 2),
        (MEOWTH_EX, 1),
        (POKE_PAD, 2),
    ]);
    let hand = if in_hand {
        [
            RIOLU,
            POKE_PAD,
            LILLIES_DETERMINATION,
            DRAW_4_SUPPORTER,
            FIGHTING,
            FIGHTING,
            FIGHTING,
        ]
    } else {
        [RIOLU, POKE_PAD, MEOWTH_EX, FIGHTING, FIGHTING, FIGHTING, FIGHTING]
    };
    let prizes = [MAKUHITA, FIGHTING, FIGHTING, FIGHTING, POKE_PAD, RIOLU];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    play_first(&mut s, POKE_PAD);
    s
}

fn lillies_or_draw_4_in_hand() -> Session<'static> {
    lillies_or_draw_4(true)
}

fn meowth_ex_picks_lillies_or_draw_4() -> Session<'static> {
    lillies_or_draw_4(false)
}

/// Going second, after a Poké Pad that found nothing (the prizes known, one Riolu and one
/// Solrock among them): Lillie's Determination draws 8 of the 18 cards then in the deck, 1
/// Riolu, 1 Solrock, a Poké Pad, a Fighting Gong, an Ultra Ball (each can find either) and 13
/// others (Makuhita, Psychic Energy, Mega Lucario ex). The hand's other cards can't be played
/// (Mega Lucario ex has no Riolu to evolve) but the Energy.
fn lillies_with_searches() -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 2),
        (SOLROCK, 2),
        (POKE_PAD, 2),
        (FIGHTING_GONG, 1),
        (ULTRA_BALL, 1),
        (LILLIES_DETERMINATION, 1),
        (MAKUHITA, 2),
        (PSYCHIC, 12),
        (MEGA_LUCARIO_EX, 4),
    ]);
    let hand = [
        MAKUHITA,
        POKE_PAD,
        LILLIES_DETERMINATION,
        PSYCHIC,
        PSYCHIC,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
    ];
    let prizes = [RIOLU, SOLROCK, PSYCHIC, PSYCHIC, PSYCHIC, MEGA_LUCARIO_EX];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

/// Going second, after a Poké Pad that found nothing: Riolu and Solrock in hand, Makuhita
/// short, and the test-only Draw 4 Supporter (shuffle the hand in, draw 4) the only way on.
/// It draws 4 of the 8 cards then in the deck (Makuhita, a Poké Pad, an Ultra Ball, Riolu,
/// Solrock, 2 Mega Lucario ex, a Psychic Energy; 7 with the Energy attached first): a hand of
/// Riolu, Solrock
/// and a Poké Pad is covered, one with an Ultra Ball in its place isn't (its two discards
/// would take a goal card).
fn draw_4_near_an_empty_deck() -> Session<'static> {
    let deck = contents(&[
        (RIOLU, 1),
        (SOLROCK, 1),
        (MAKUHITA, 2),
        (POKE_PAD, 2),
        (ULTRA_BALL, 1),
        (FIGHTING_GONG, 1),
        (DRAW_4_SUPPORTER, 1),
        (MEGA_LUCARIO_EX, 4),
        (PSYCHIC, 4),
    ]);
    let hand = [
        MAKUHITA,
        POKE_PAD,
        DRAW_4_SUPPORTER,
        RIOLU,
        SOLROCK,
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
    ];
    let prizes = [
        MEGA_LUCARIO_EX,
        MEGA_LUCARIO_EX,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        FIGHTING_GONG,
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

pub(super) const BOARDS: &[Board] = &[
    Board {
        name: "tiny deck after the draw",
        build: tiny_deck_after_the_draw,
        goals: &[
            &["Mega Lucario ex"],
            &["Riolu", "Makuhita"],
            &["Riolu", "Mega Lucario ex"],
        ],
    },
    Board {
        name: "Fighting Gong's prizes chance",
        build: fighting_gongs_prizes_chance,
        goals: &[&["Riolu"], &["Solrock"]],
    },
    Board {
        name: "Lunar Cycle after Fighting Gong",
        build: lunar_cycle_after_fighting_gong,
        goals: &[&["Hariyama"], &["Lunatone"]],
    },
    Board {
        name: "Lillie's draw",
        build: lillies_draw,
        goals: &[&["Riolu"], &["Meowth ex"]],
    },
    Board {
        name: "Lillie's draw with Ultra Ball",
        build: lillies_draw_with_ultra_ball,
        goals: &[&["Riolu"], &["Meowth ex"]],
    },
    Board {
        name: "Damage Items before Lillie's",
        build: damage_items_before_lillies,
        goals: &[&["Makuhita"], &["Riolu", "Makuhita"]],
    },
    Board {
        name: "kit cards",
        build: kit_cards,
        goals: &[&["Makuhita"], &["Riolu", "Makuhita"]],
    },
    Board {
        name: "Lillie's or Draw 4 in hand",
        build: lillies_or_draw_4_in_hand,
        goals: &[&["Makuhita"]],
    },
    Board {
        name: "Meowth ex picks Lillie's or Draw 4",
        build: meowth_ex_picks_lillies_or_draw_4,
        goals: &[&["Makuhita"]],
    },
    Board {
        name: "Lillie's with Pad, Gong and Ultra Ball",
        build: lillies_with_searches,
        goals: &[&["Riolu", "Solrock"]],
    },
    Board {
        name: "Draw 4 near an empty deck",
        build: draw_4_near_an_empty_deck,
        goals: &[&["Riolu", "Solrock", "Makuhita"]],
    },
];

pub(super) fn board(name: &str) -> &'static Board {
    BOARDS
        .iter()
        .find(|b| b.name == name)
        .unwrap_or_else(|| panic!("no small board {name}"))
}

/// A kept answer: the plain search's odds for a board's goal.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub(super) struct Kept {
    pub board: String,
    pub goal: Vec<String>,
    pub odds: f64,
}

/// Every kept answer.
pub(super) fn kept_list() -> Vec<Kept> {
    read_kept()
}

fn read_kept() -> Vec<Kept> {
    let path = format!("{}/{KEPT}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap()
}

/// The kept odds for a board's goal.
pub(super) fn kept_odds(board: &str, goal: &[&str]) -> f64 {
    read_kept()
        .into_iter()
        .find(|k| k.board == board && k.goal.iter().map(String::as_str).eq(goal.iter().copied()))
        .unwrap_or_else(|| panic!("{board}, {goal:?} isn't kept: rewrite the list"))
        .odds
}

/// The board's goal searched with these speed-ups, within the budget.
pub(super) fn search(board: &Board, goal: &[&str], speed_ups: SpeedUps) -> (f64, SearchStats) {
    let s = (board.build)();
    let record = s.record();
    let (answer, stats) = odds_within(
        cards(),
        record,
        record.main_line_end(),
        &all_in_hand(goal),
        Horizon::ThisTurn,
        speed_ups,
        BUDGET,
    )
    .unwrap_or_else(|e| panic!("{}, {goal:?}: {e:?}", board.name));
    (number(answer), stats)
}

/// A speed-up rule's test: the board's goal with every speed-up, and with `without` (every
/// speed-up but the rule), each gives the kept odds, and the rule on searches fewer positions.
/// The positions with it and without it, for a test that states a bound.
pub(super) fn rule_test(board_name: &str, goal: &[&str], without: SpeedUps) -> (u64, u64) {
    rule_test_with(board_name, goal, SpeedUps::ALL, without)
}

/// `rule_test`, with the rule on in `with` (for a rule a later one takes the place of: the
/// later one off on both sides).
pub(super) fn rule_test_with(
    board_name: &str,
    goal: &[&str],
    with: SpeedUps,
    without: SpeedUps,
) -> (u64, u64) {
    let kept = kept_odds(board_name, goal);
    let b = board(board_name);
    let (on, with_stats) = search(b, goal, with);
    let (off, without_stats) = search(b, goal, without);
    assert!(
        close(on, kept),
        "{board_name}, {goal:?}: {on} with the rule vs the kept {kept}"
    );
    assert!(
        close(off, kept),
        "{board_name}, {goal:?}: {off} without the rule vs the kept {kept}"
    );
    let (with, without) = (with_stats.positions, without_stats.positions);
    assert!(
        with < without,
        "{board_name}, {goal:?}: {with} positions with the rule, {without} without"
    );
    (with, without)
}

#[test]
fn every_small_board_goal_is_kept() {
    let kept = read_kept();
    for board in BOARDS {
        for goal in board.goals {
            kept_odds(board.name, goal);
        }
    }
    let goals: usize = BOARDS.iter().map(|b| b.goals.len()).sum();
    assert_eq!(
        kept.len(),
        goals,
        "the kept list has goals no board has: rewrite it"
    );
}

/// Every board and goal with every speed-up, and with each left out (the flags taken from
/// `SpeedUps` itself), give the kept odds: side by side, a thread each.
#[test]
fn on_the_small_boards_the_speed_ups_give_the_kept_odds() {
    let mut each = vec![("none left out".to_string(), SpeedUps::ALL)];
    each.extend(
        SpeedUps::each_left_out()
            .into_iter()
            .map(|(flag, s)| (format!("{flag} left out"), s)),
    );
    let kept = read_kept();
    std::thread::scope(|scope| {
        for (which, speed_ups) in &each {
            for k in &kept {
                scope.spawn(move || {
                    let goal: Vec<&str> = k.goal.iter().map(String::as_str).collect();
                    let (odds, _) = search(board(&k.board), &goal, *speed_ups);
                    assert!(
                        close(odds, k.odds),
                        "{which}, {}, {goal:?}: {odds} vs the kept {}",
                        k.board,
                        k.odds
                    );
                });
            }
        }
    });
}

/// Rewrites the kept list with the plain search over every board (checking the speed-ups
/// agree). Run it after an engine or card-file change, and at a milestone's end.
#[test]
#[ignore]
fn rewrite_the_small_boards_kept_odds() {
    let kept: Vec<Kept> = std::thread::scope(|scope| {
        let handles: Vec<_> = BOARDS
            .iter()
            .flat_map(|board| board.goals.iter().map(move |goal| (board, *goal)))
            .map(|(board, goal)| {
                scope.spawn(move || {
                    let start = std::time::Instant::now();
                    let (plain, plain_stats) = search_plain(board, goal);
                    let (fast, fast_stats) = search(board, goal, SpeedUps::ALL);
                    assert!(close(fast, plain), "{}, {goal:?}: {fast} vs {plain}", board.name);
                    eprintln!(
                        "{}, {goal:?}: {plain:.6}, {} positions plain, {} with the speed-ups, {:?}",
                        board.name,
                        plain_stats.positions,
                        fast_stats.positions,
                        start.elapsed()
                    );
                    Kept {
                        board: board.name.to_string(),
                        goal: goal.iter().map(|g| g.to_string()).collect(),
                        odds: plain,
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let path = format!("{}/{KEPT}", env!("CARGO_MANIFEST_DIR"));
    std::fs::write(&path, serde_json::to_string_pretty(&kept).unwrap() + "\n").unwrap();
    eprintln!("{} kept in {KEPT}", kept.len());
}

/// The plain search, with no budget.
fn search_plain(board: &Board, goal: &[&str]) -> (f64, SearchStats) {
    let s = (board.build)();
    let record = s.record();
    let (answer, stats) = odds_with(
        cards(),
        record,
        record.main_line_end(),
        &all_in_hand(goal),
        Horizon::ThisTurn,
        SpeedUps::NONE,
    )
    .unwrap();
    (number(answer), stats)
}
