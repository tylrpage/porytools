//! First odds (ticket M6 05): In hand goals by the end of this turn, through the solver's
//! seam (record + node + goal + horizon → odds). Expected values come from oracles that
//! share no code with the solver or the engine: a brute force over tiny decks that knows the
//! cards from their text, and the closed form on decks with no search or draw cards.

use std::collections::BTreeMap;

use crate::cards::testing::*;
use crate::engine::Session;
use crate::game::record::Contents;
use crate::game::{Record, project};

use super::{CardGroup, Goal, GoalOdds, Horizon, SpeedUps, odds, odds_with};

mod and_in_hand;
mod can_attack;
mod capped_groups;
mod ceiling;
mod discard_choice;
mod draw_before_shuffle;
mod drawing_abilities;
mod draws_on_pieces;
mod energy_attached;
mod folded_parts;
mod free_thins;
mod full_bench;
mod goals;
mod harmless_limits;
mod in_hand_no_way;
mod in_play_counts;
mod in_play_loop;
mod in_play_piece;
mod inert;
mod judged_thins;
mod keys;
mod line_rules;
mod line_tree;
mod map_active;
mod map_costs;
mod map_draws;
mod map_range;
mod map_searches;
mod map_switch_cost;
mod map_ways;
mod next_turn;
mod out_classes;
mod outs;
mod recovery;
mod report;
mod requirement_ways;
mod run_away_draw;
mod same_copy;
mod setup;
mod several_energy;
mod several_wanted;
mod share;
mod small_boards;
mod spent_outs;
mod stadium_in_play;
mod sure_out_groups;
mod take_nothing;
mod the_rest;
mod thin;
mod thinning_before_shuffle;
mod too_big;
#[cfg(feature = "trace")]
mod trace;
mod turning_off;
mod unknown_prizes;

const RIOLU: &str = "MEG-76"; // Basic
const MAKUHITA: &str = "MEG-72"; // Basic
const MEGA_LUCARIO_EX: &str = "MEG-77"; // Stage 1, Rule Box
const FIGHTING: &str = "MEE-14"; // Basic Energy
const ULTRA_BALL: &str = "MEG-131";
const POKE_PAD: &str = "POR-81";
const HARIYAMA: &str = "MEG-73"; // Stage 1

fn name(print: &str) -> String {
    cards().of_print(print).unwrap().name.clone()
}

fn in_hand(print: &str, at_least: u32) -> Goal {
    Goal::InHand {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least,
    }
}

fn number(answer: GoalOdds) -> f64 {
    match answer {
        GoalOdds::Odds { odds } => odds,
        GoalOdds::AlreadyTrue => panic!("already true"),
    }
}

fn solved(record: &Record, node: Option<usize>, goal: &Goal, speed_ups: SpeedUps) -> f64 {
    let (answer, _) = odds_with(cards(), record, node, goal, Horizon::ThisTurn, speed_ups).unwrap();
    number(answer)
}

/// The odds from the plain search, after checking that the speed-ups give the same.
fn odds_at(record: &Record, node: Option<usize>, goal: &Goal) -> f64 {
    let plain = solved(record, node, goal, SpeedUps::NONE);
    let fast = solved(record, node, goal, SpeedUps::ALL);
    assert!(
        close(fast, plain),
        "{goal:?}: {fast} with the speed-ups vs {plain}"
    );
    plain
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

// The brute force. A hand or deck is a bag of prints. What it knows of each card is from the
// card's text: Riolu and Makuhita are Basic Pokémon, Hariyama a Stage 1, Mega Lucario ex a
// Stage 1 with a Rule Box, Basic Fighting Energy is attached once a turn; Ultra Ball discards 2 other cards and
// searches the deck for a Pokémon into the hand; Poké Pad searches for a Pokémon without a
// Rule Box. A search may find nothing. Retreating and attacking only move cards in play, and
// the goal is checked before an attack, so they're left out. No evolving on your first turn.

type Bag = BTreeMap<&'static str, u32>;

fn bag(prints: &[&'static str]) -> Bag {
    let mut b = Bag::new();
    for p in prints {
        *b.entry(p).or_default() += 1;
    }
    b
}

fn without(b: &Bag, print: &'static str) -> Bag {
    let mut b = b.clone();
    let n = b.get_mut(print).unwrap();
    *n -= 1;
    if *n == 0 {
        b.remove(print);
    }
    b
}

fn with(b: &Bag, print: &'static str) -> Bag {
    let mut b = b.clone();
    *b.entry(print).or_default() += 1;
    b
}

fn size(b: &Bag) -> u32 {
    b.values().sum()
}

fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

/// The decks you might have, each with its weight: every way the prizes could have been
/// dealt from the cards you haven't seen.
type Belief = Vec<(Bag, f64)>;

fn prior(unseen: &Bag, prizes: u32) -> Belief {
    fn deal(rest: &[(&'static str, u32)], prizes: u32, deck: Bag, w: f64, out: &mut Belief) {
        let Some(((print, n), rest)) = rest.split_first() else {
            if prizes == 0 {
                out.push((deck, w));
            }
            return;
        };
        for k in 0..=(*n).min(prizes) {
            let mut deck = deck.clone();
            if n - k > 0 {
                deck.insert(print, n - k);
            }
            deal(rest, prizes - k, deck, w * choose(*n, k), out);
        }
    }
    let list: Vec<_> = unseen.iter().map(|(p, n)| (*p, *n)).collect();
    let mut out = Vec::new();
    deal(&list, prizes, Bag::new(), 1.0, &mut out);
    out
}

/// A goal for the brute force.
type Check = Box<dyn Fn(&Bag) -> bool>;

struct Brute<'g> {
    goal: &'g dyn Fn(&Bag) -> bool,
}

impl Brute<'_> {
    /// The draw for turn, then the best play.
    fn draw_then_best(&self, hand: &Bag, belief: &Belief) -> f64 {
        let total: f64 = belief.iter().map(|(_, w)| w).sum();
        let prints: Vec<&'static str> = belief.iter().flat_map(|(d, _)| d.keys().copied()).collect();
        let mut prints = prints;
        prints.sort();
        prints.dedup();
        prints
            .into_iter()
            .map(|c| {
                let next: Belief = belief
                    .iter()
                    .filter(|(d, _)| d.contains_key(c))
                    .map(|(d, w)| (without(d, c), w * d[c] as f64 / size(d) as f64))
                    .collect();
                let p: f64 = next.iter().map(|(_, w)| w).sum::<f64>() / total;
                p * self.best(&with(hand, c), 0, false, &next)
            })
            .sum()
    }

    fn best(&self, hand: &Bag, bench: u32, attached: bool, belief: &Belief) -> f64 {
        let mut best: f64 = if (self.goal)(hand) { 1.0 } else { 0.0 };
        let deck_size = size(&belief[0].0);
        for &c in hand.keys() {
            let rest = without(hand, c);
            let v = match c {
                RIOLU | MAKUHITA if bench < 5 => self.best(&rest, bench + 1, attached, belief),
                FIGHTING if !attached => self.best(&rest, bench, true, belief),
                ULTRA_BALL if deck_size > 0 => {
                    let mut v: f64 = 0.0;
                    for (a, b) in pairs(&rest) {
                        let left = without(&without(&rest, a), b);
                        v = v.max(self.search(&left, bench, attached, belief, &|p| {
                            matches!(p, RIOLU | MAKUHITA | MEGA_LUCARIO_EX | HARIYAMA)
                        }));
                    }
                    v
                }
                POKE_PAD if deck_size > 0 => self.search(&rest, bench, attached, belief, &|p| {
                    matches!(p, RIOLU | MAKUHITA | HARIYAMA)
                }),
                _ => 0.0,
            };
            best = best.max(v);
        }
        best
    }

    /// A search: you see your deck (so which of the decks you might have it is), then take
    /// one card it allows, or none.
    fn search(
        &self,
        hand: &Bag,
        bench: u32,
        attached: bool,
        belief: &Belief,
        allows: &dyn Fn(&str) -> bool,
    ) -> f64 {
        let total: f64 = belief.iter().map(|(_, w)| w).sum();
        belief
            .iter()
            .map(|(deck, w)| {
                let mut v = self.best(hand, bench, attached, &vec![(deck.clone(), 1.0)]);
                for &c in deck.keys().filter(|c| allows(c)) {
                    let next = vec![(without(deck, c), 1.0)];
                    v = v.max(self.best(&with(hand, c), bench, attached, &next));
                }
                w / total * v
            })
            .sum()
    }
}

/// Every set of 2 cards from the bag.
fn pairs(b: &Bag) -> Vec<(&'static str, &'static str)> {
    let keys: Vec<_> = b.keys().copied().collect();
    let mut out = Vec::new();
    for (i, &a) in keys.iter().enumerate() {
        for &c in &keys[i..] {
            if a != c || b[a] >= 2 {
                out.push((a, c));
            }
        }
    }
    out
}

// The tiny deck: 16 cards, so 9 unseen after the opening hand: 6 prizes and 3 in the deck
// before the draw for turn.
const TINY_DECK: [(&str, u32); 7] = [
    (RIOLU, 3),
    (MAKUHITA, 2),
    (MEGA_LUCARIO_EX, 2),
    (HARIYAMA, 3),
    (FIGHTING, 2),
    (ULTRA_BALL, 2),
    (POKE_PAD, 2),
];

fn tiny_deck() -> Contents {
    TINY_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect()
}

/// Riolu Active; in hand Ultra Ball, Poké Pad, 3 Hariyama, Makuhita.
const TINY_HAND: [&str; 7] = [
    RIOLU, ULTRA_BALL, POKE_PAD, HARIYAMA, HARIYAMA, HARIYAMA, MAKUHITA,
];

/// Cards you haven't seen: the deck less the opening hand (2 Riolu, Makuhita, 2 Mega Lucario
/// ex, 2 Fighting, Ultra Ball, Poké Pad).
fn tiny_unseen() -> Bag {
    let mut unseen: Bag = TINY_DECK.into_iter().collect();
    for c in TINY_HAND {
        unseen = without(&unseen, c);
    }
    unseen
}

/// Prizes that can be dealt after you draw Fighting, leaving Mega Lucario ex and Ultra Ball
/// in the deck.
const PRIZES_A: [&str; 6] = [RIOLU, RIOLU, MAKUHITA, MEGA_LUCARIO_EX, FIGHTING, POKE_PAD];
/// Leaving Makuhita and Poké Pad in the deck.
const PRIZES_B: [&str; 6] = [
    MEGA_LUCARIO_EX,
    MEGA_LUCARIO_EX,
    RIOLU,
    RIOLU,
    FIGHTING,
    ULTRA_BALL,
];

/// Each goal for the solver, with the same goal for the brute force.
fn tiny_goals() -> Vec<(Goal, Check)> {
    let n = |b: &Bag, p: &str| b.get(p).copied().unwrap_or(0);
    vec![
        (
            in_hand(MEGA_LUCARIO_EX, 1),
            Box::new(move |b| n(b, MEGA_LUCARIO_EX) >= 1),
        ),
        (
            Goal::And {
                parts: vec![in_hand(RIOLU, 1), in_hand(MAKUHITA, 2)],
            },
            Box::new(move |b| n(b, RIOLU) >= 1 && n(b, MAKUHITA) >= 2),
        ),
        (
            Goal::Or {
                parts: vec![in_hand(MEGA_LUCARIO_EX, 2), in_hand(RIOLU, 2)],
            },
            Box::new(move |b| n(b, MEGA_LUCARIO_EX) >= 2 || n(b, RIOLU) >= 2),
        ),
        (
            Goal::And {
                parts: vec![in_hand(ULTRA_BALL, 1), in_hand(MEGA_LUCARIO_EX, 1)],
            },
            Box::new(move |b| n(b, ULTRA_BALL) >= 1 && n(b, MEGA_LUCARIO_EX) >= 1),
        ),
        (
            Goal::And {
                parts: vec![
                    Goal::Or {
                        parts: vec![in_hand(RIOLU, 1), in_hand(POKE_PAD, 1)],
                    },
                    in_hand(MAKUHITA, 2),
                    in_hand(MEGA_LUCARIO_EX, 1),
                ],
            },
            Box::new(move |b| {
                (n(b, RIOLU) >= 1 || n(b, POKE_PAD) >= 1) && n(b, MAKUHITA) >= 2 && n(b, MEGA_LUCARIO_EX) >= 1
            }),
        ),
    ]
}

#[test]
fn after_the_draw_on_a_tiny_deck_the_odds_match_brute_force() {
    // You drew Fighting.
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    let hand = with(&bag(&TINY_HAND[1..]), FIGHTING);
    let belief = prior(&without(&tiny_unseen(), FIGHTING), 6);
    for (goal, check) in tiny_goals() {
        let brute = Brute { goal: &*check }.best(&hand, 0, false, &belief);
        let solved = odds_at(record, record.main_line_end(), &goal);
        assert!(close(solved, brute), "{goal:?}: {solved} vs {brute}");
    }
}

#[test]
fn each_speed_up_alone_gives_the_plain_searchs_odds() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    for (goal, _) in tiny_goals() {
        let plain = solved(record, record.main_line_end(), &goal, SpeedUps::NONE);
        for (flag, speed_ups) in SpeedUps::each_alone() {
            let fast = solved(record, record.main_line_end(), &goal, speed_ups);
            assert!(
                close(fast, plain),
                "{goal:?} with {flag} alone: {fast} vs {plain}"
            );
        }
    }
}

/// The speed-ups one at a time come from the flags themselves: together they are every
/// speed-up there is, so a new flag is checked the moment it exists.
#[test]
fn each_speed_up_alone_and_left_out_covers_every_flag() {
    let union = SpeedUps::each_alone()
        .into_iter()
        .fold(SpeedUps::NONE, |a, (_, b)| a.or(b));
    assert_eq!(union, SpeedUps::ALL);
    let left_out = SpeedUps::each_left_out();
    assert_eq!(left_out.len(), SpeedUps::each_alone().len());
    for (flag, speed_ups) in left_out {
        assert_ne!(speed_ups, SpeedUps::ALL, "{flag}");
    }
}

#[test]
fn before_the_draw_on_a_tiny_deck_the_odds_match_brute_force() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_B, FIGHTING);
    let record = s.record();
    // The node before your turn 1's draw.
    let before = Some(record.nodes.len() - 2);
    let hand = bag(&TINY_HAND[1..]);
    let belief = prior(&tiny_unseen(), 6);
    for (goal, check) in tiny_goals() {
        let brute = Brute { goal: &*check }.draw_then_best(&hand, &belief);
        let solved = odds_at(record, before, &goal);
        assert!(close(solved, brute), "{goal:?}: {solved} vs {brute}");
    }
}

#[test]
fn the_real_prizes_dont_change_the_odds() {
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    let a = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let b = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_B, FIGHTING);
    let (a, b) = (a.record(), b.record());
    assert_eq!(
        odds_at(a, a.main_line_end(), &goal),
        odds_at(b, b.main_line_end(), &goal)
    );
}

#[test]
fn from_an_all_seeing_record_the_odds_are_the_turn_players_projections() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    let seen = project(record, 0).unwrap();
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    for node in [record.main_line_end(), Some(record.nodes.len() - 2)] {
        assert_eq!(odds_at(record, node, &goal), odds_at(&seen, node, &goal));
    }
}

#[test]
fn two_runs_give_the_same_answer() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    let goal = in_hand(MEGA_LUCARIO_EX, 1);
    let first = odds(cards(), record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap();
    let second = odds(cards(), record, record.main_line_end(), &goal, Horizon::ThisTurn).unwrap();
    assert_eq!(first, second);
}

#[test]
fn a_goal_that_holds_at_the_node_is_already_true() {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_A, FIGHTING);
    let record = s.record();
    let goal = Goal::And {
        parts: vec![in_hand(ULTRA_BALL, 1), in_hand(HARIYAMA, 2)],
    };
    for node in [record.main_line_end(), Some(record.nodes.len() - 2)] {
        assert_eq!(
            odds(cards(), record, node, &goal, Horizon::ThisTurn),
            Ok(GoalOdds::AlreadyTrue)
        );
    }
}

#[test]
fn a_line_that_plays_the_goal_card_doesnt_reach_an_in_hand_goal_for_it() {
    // Your one Ultra Ball is the only way to Mega Lucario ex: playing it takes it out of your
    // hand, so Ultra Ball and Mega Lucario ex in hand can't both hold at the end of the turn.
    let hand = [
        RIOLU, ULTRA_BALL, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let deck = vec![
        (RIOLU.into(), 4),
        (MEGA_LUCARIO_EX.into(), 4),
        (FIGHTING.into(), 48),
        (ULTRA_BALL.into(), 4),
    ];
    let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    let both = Goal::And {
        parts: vec![in_hand(ULTRA_BALL, 1), in_hand(MEGA_LUCARIO_EX, 1)],
    };
    assert_eq!(odds_at(record, record.main_line_end(), &both), 0.0);
    // Mega Lucario ex alone: found unless all 4 are prized, from the 60 − 7 − 1 = 52 cards
    // unseen.
    let found = 1.0 - choose(48, 2) / choose(52, 6);
    let solved = odds_at(record, record.main_line_end(), &in_hand(MEGA_LUCARIO_EX, 1));
    assert!(close(solved, found), "{solved} vs {found}");
}

// The closed form: a deck with no search or draw cards, from before your draw for turn.
// Every unseen card is equally likely to be the one drawn.

fn plain_deck() -> Contents {
    vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)]
}

#[test]
fn with_no_search_or_draw_cards_the_odds_match_the_closed_form() {
    // Going second; after your turn 1 (you drew Fighting) the passive opponent's turn, then
    // your turn 2's draw. Unseen: 60 − 7 − 1 = 52: 2 Riolu, 4 Makuhita, 46 Fighting.
    let hand = [RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(plain_deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
    next_turn(&mut s, FIGHTING);
    let record = s.record();
    let before = Some(record.nodes.len() - 2);
    let cases = [
        (in_hand(MAKUHITA, 1), 4.0 / 52.0),
        (in_hand(RIOLU, 2), 2.0 / 52.0),
        // 6 Fighting in hand.
        (in_hand(FIGHTING, 7), 46.0 / 52.0),
        (in_hand(FIGHTING, 8), 0.0),
        (
            Goal::Or {
                parts: vec![in_hand(MAKUHITA, 1), in_hand(RIOLU, 2)],
            },
            6.0 / 52.0,
        ),
        (
            Goal::And {
                parts: vec![in_hand(MAKUHITA, 1), in_hand(RIOLU, 2)],
            },
            0.0,
        ),
    ];
    for (goal, expected) in cases {
        let solved = odds_at(record, before, &goal);
        assert!(close(solved, expected), "{goal:?}: {solved} vs {expected}");
    }
}

#[test]
fn a_group_of_prints_counts_together() {
    // 2 Riolu or Makuhita: the one Riolu in hand and the draw, from 52 unseen with 2 Riolu
    // and 4 Makuhita.
    let hand = [RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(plain_deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
    next_turn(&mut s, FIGHTING);
    let record = s.record();
    let goal = Goal::InHand {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![RIOLU.into(), MAKUHITA.into()],
        },
        at_least: 2,
    };
    let solved = odds_at(record, Some(record.nodes.len() - 2), &goal);
    assert!(close(solved, 6.0 / 52.0), "{solved}");
}

// A small deck with Lillie's Determination and blank Trainers (M6 11): the
// speed-ups of ticket 11 (alike cards, early exit, hints) against the plain search, which
// is the reference.
const LILLIES_DETERMINATION: &str = "MEG-119"; // Supporter: shuffle your hand in, draw 6 (8 with 6 prizes)
const BOSSS_ORDERS: &str = "MEG-114"; // Supporter: needs an opponent's Benched Pokémon

const TRAINER_DECK: [(&str, u32); 8] = [
    (RIOLU, 2),
    (MAKUHITA, 2),
    (FIGHTING, 2),
    (LILLIES_DETERMINATION, 2),
    (BLANK_SUPPORTER, 2),
    (BOSSS_ORDERS, 1),
    (BLANK_ITEM, 2),
    (POKE_PAD, 2),
];

/// Riolu Active; in hand Lillie's Determination, a blank Supporter, a blank Item, Boss's Orders,
/// Fighting, Makuhita.
const TRAINER_HAND: [&str; 7] = [
    RIOLU,
    LILLIES_DETERMINATION,
    BLANK_SUPPORTER,
    BLANK_ITEM,
    BOSSS_ORDERS,
    FIGHTING,
    MAKUHITA,
];

const TRAINER_PRIZES: [&str; 6] = [RIOLU, BLANK_SUPPORTER, BLANK_ITEM, POKE_PAD, MAKUHITA, FIGHTING];

fn trainer_goals() -> Vec<Goal> {
    vec![
        in_hand(POKE_PAD, 1),
        in_hand(MAKUHITA, 2),
        in_hand(RIOLU, 1),
        Goal::And {
            parts: vec![in_hand(RIOLU, 1), in_hand(POKE_PAD, 1)],
        },
        Goal::Or {
            parts: vec![in_hand(BLANK_SUPPORTER, 2), in_hand(POKE_PAD, 1)],
        },
    ]
}

const DUNSPARCE: &str = "PRE-79"; // Basic, no Ability
const DUDUNSPARCE: &str = "PRE-80"; // Stage 1, Run Away Draw
const PSYCHIC: &str = "MEE-5"; // Basic Energy

/// Going first, your turn 3: Dunsparce Active and Benched; in hand Dudunsparce and 6 Psychic.
/// Unseen: Dunsparce, Dudunsparce, 3 Riolu, 2 Poké Pad and 4 Psychic, 6 of them prizes, 5 in
/// the deck. Run Away Draw draws 3 and shuffles Dudunsparce and its attached cards back into
/// the deck; a second Dudunsparce drawn can evolve the Active one and draw again, and then
/// only a Dunsparce benched this turn keeps you from losing.
fn run_away_draw_board() -> Session<'static> {
    let deck: Contents = [
        (DUNSPARCE, 3),
        (DUDUNSPARCE, 2),
        (RIOLU, 3),
        (POKE_PAD, 2),
        (PSYCHIC, 10),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [
        DUNSPARCE,
        DUNSPARCE,
        DUDUNSPARCE,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
        PSYCHIC,
    ];
    let prizes = [DUNSPARCE, DUDUNSPARCE, RIOLU, POKE_PAD, PSYCHIC, PSYCHIC];
    let mut s = as_you_saw_it(&your_turn_1(deck, &hand, 1, &prizes, PSYCHIC), 0);
    next_turn(&mut s, PSYCHIC);
    s
}

#[test]
fn dominance_keeps_benching_a_basic_when_a_pokemon_can_leave_play() {
    // Benching a Dunsparce with no Ability isn't "only a card out of the hand" when Run Away
    // Draw can take the last other Pokémon out of play. Dominance pruning skipped it: 0.8009
    // instead of the plain search's 0.8145. Compared with transpositions on both sides (the
    // plain search takes 5.8M positions).
    let s = run_away_draw_board();
    let record = s.record();
    let node = record.main_line_end();
    let goal = in_hand(RIOLU, 1);
    let reference = SpeedUps {
        transpositions: true,
        ..SpeedUps::NONE
    };
    let plain = solved(record, node, &goal, reference);
    let pruned = solved(
        record,
        node,
        &goal,
        SpeedUps {
            dominance: true,
            ..reference
        },
    );
    assert!(close(pruned, plain), "{pruned} vs {plain}");
}

#[test]
fn with_supporters_and_blank_trainers_the_speed_ups_give_the_plain_searchs_odds() {
    // Going second, so Lillie's Determination can be played; you drew Lillie's Determination.
    let deck: Contents = TRAINER_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let s = your_turn_1_going_second(deck, &TRAINER_HAND, 0, &TRAINER_PRIZES, LILLIES_DETERMINATION);
    let record = s.record();
    let node = record.main_line_end();
    let none = SpeedUps::NONE;
    let all = SpeedUps::ALL;
    let settings = [
        all,
        SpeedUps { hints: false, ..all },
        SpeedUps {
            alike_cards: true,
            ..none
        },
        SpeedUps {
            early_exit: true,
            ..none
        },
        SpeedUps {
            dominance: true,
            ..none
        },
        SpeedUps { hints: true, ..none },
    ];
    let mut between = 0;
    for goal in trainer_goals() {
        let plain = solved(record, node, &goal, none);
        between += (plain > 0.0 && plain < 1.0) as usize;
        for speed_ups in settings {
            let fast = solved(record, node, &goal, speed_ups);
            assert!(
                close(fast, plain),
                "{goal:?} with {speed_ups:?}: {fast} vs {plain}"
            );
        }
    }
    assert!(between >= 3, "{between} goals strictly between 0 and 1");
}

#[test]
fn by_your_next_turn_supporters_played_this_turn_dont_make_them_alike_next_turn() {
    // A blank Supporter played this turn leaves Lillie's Determination unplayable until
    // the turn ends, but next turn it draws again: this turn's Prizes chance must keep it
    // apart from the blank Supporter. And before your first deck search, drawing the blank
    // Supporter or Lillie's
    // Determination changes what you know of your deck differently, so they stay apart then
    // too.
    let deck: Contents = [
        (RIOLU, 2),
        (MAKUHITA, 3),
        (FIGHTING, 7),
        (BLANK_SUPPORTER, 2),
        (LILLIES_DETERMINATION, 2),
        (POKE_PAD, 1),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [
        RIOLU,
        BLANK_SUPPORTER,
        POKE_PAD,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let prizes = [
        RIOLU,
        MAKUHITA,
        MAKUHITA,
        MAKUHITA,
        BLANK_SUPPORTER,
        LILLIES_DETERMINATION,
    ];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING);
    let record = s.record();
    let node = record.main_line_end();
    let goal = in_hand(MAKUHITA, 2);
    let by = |speed_ups| {
        let (answer, _) = odds_with(cards(), record, node, &goal, Horizon::NextTurn, speed_ups).unwrap();
        number(answer)
    };
    let plain = by(SpeedUps::NONE);
    assert!(plain > 0.0 && plain < 1.0, "{plain}");
    let none = SpeedUps::NONE;
    for speed_ups in [
        SpeedUps::ALL,
        SpeedUps {
            hints: false,
            ..SpeedUps::ALL
        },
        SpeedUps {
            alike_cards: true,
            ..none
        },
    ] {
        let fast = by(speed_ups);
        assert!(
            close(fast, plain),
            "{goal:?} with {speed_ups:?}: {fast} vs {plain}"
        );
    }
}
