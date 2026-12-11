//! The line tree on real mid-turn nodes of a real Live game (ticket M6 08): every line,
//! written as a branch of the record, passes check, and seeded sampled play that follows the
//! tree's decisions agrees with its number. The sampled play shares no code with the solver:
//! it draws from the deck as the player knew it and checks the goal from the board.

use std::time::Instant;

use porytools_solver::card_data::Cards;
use porytools_solver::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
use porytools_solver::game::action::Coin;
use porytools_solver::game::record::{Contents, Node};
use porytools_solver::game::{self, Print, Record, State};
use porytools_solver::solver::{
    Expand, GoalAnswer, GoalOdds, Horizon, LineStep, LineTree, SpeedUps, line_tree_with, odds_with,
};

mod common;
use common::cards;
use common::solver::{import_log, in_hand_all};

const GAME: &str = "mlucario-ceruledge";

fn tree(
    cards: &Cards,
    record: &Record,
    node: usize,
    names: &[&str],
    speed_ups: SpeedUps,
    expand: Expand,
) -> LineTree {
    let goal = in_hand_all(names);
    let (answer, _) = line_tree_with(
        cards,
        record,
        Some(node),
        &goal,
        Horizon::ThisTurn,
        speed_ups,
        expand,
    )
    .unwrap();
    match answer {
        GoalAnswer::Odds { tree, .. } => *tree,
        GoalAnswer::AlreadyTrue => panic!("already true"),
    }
}

/// Whether every name is in the player's hand, from the board.
fn all_in_hand(cards: &Cards, state: &State, names: &[&str]) -> bool {
    let hand: Vec<&str> = state.players[0]
        .hand
        .iter()
        .filter_map(|&id| state.print_of(id))
        .filter_map(|print| cards.of_print(print))
        .map(|c| c.name.as_str())
        .collect();
    names.iter().all(|n| hand.contains(n))
}

/// Every expanded line of the tree: the record with its nodes after it, and how it ends.
fn lines(tree: &LineTree) -> Vec<(Record, bool)> {
    fn go(step: &LineStep, record: &Record, out: &mut Vec<(Record, bool)>) {
        let with = |nodes: &[Node]| {
            let mut r = record.clone();
            r.nodes.extend(nodes.iter().cloned());
            r
        };
        match step {
            LineStep::Command { nodes, next, .. } | LineStep::Choice { nodes, next, .. } => {
                go(next, &with(nodes), out)
            }
            LineStep::Options { options, .. } => {
                for option in options {
                    go(&option.line, record, out);
                }
            }
            LineStep::Chance {
                odds,
                outcomes,
                no_way,
                ..
            } => {
                let rest = no_way.iter();
                let total: f64 = outcomes.iter().map(|o| o.chance).sum::<f64>()
                    + rest.clone().map(|o| o.chance).sum::<f64>();
                assert!((total - 1.0).abs() < 1e-9, "the chances sum to {total}");
                let weighted: f64 = outcomes.iter().map(|o| o.chance * o.odds).sum::<f64>()
                    + rest.map(|o| o.chance * o.odds).sum::<f64>();
                assert!((weighted - odds).abs() < 1e-9, "{weighted} vs {odds}");
                for branch in outcomes {
                    if let Some(next) = &branch.next {
                        assert!((next.odds() - branch.odds).abs() < 1e-9);
                        go(next, &with(&branch.nodes), out);
                    }
                }
            }
            LineStep::End { reached } => out.push((record.clone(), *reached)),
        }
    }
    let mut out = Vec::new();
    go(&tree.root, &tree.record, &mut out);
    out
}

/// Nodes of your turns with a command, and goals for cards still in your deck there: before
/// and after your first deck search, with lines through the Prizes chance.
const NODES: [(usize, &[&str]); 4] = [
    (28, &["Solrock", "Riolu"]),
    (28, &["Lunatone", "Riolu"]),
    (29, &["Solrock", "Riolu"]),
    (44, &["Mega Lucario ex", "Riolu"]),
];

#[test]
fn every_line_of_the_tree_on_real_mid_turn_nodes_is_a_branch_that_passes_check() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let mut count = 0;
    for (node, names) in NODES {
        let tree = tree(&cards, &record, node, names, SpeedUps::ALL, Expand::SHOWN);
        assert_eq!(tree.record.nodes.len(), node + 1, "cut at the node");
        for (line, reached) in lines(&tree) {
            count += 1;
            assert_eq!(game::check(&line), Vec::new(), "node {node}, {names:?}");
            assert!(
                line.nodes[node + 1..].iter().all(|n| n.parent.is_none()),
                "a line follows the node"
            );
            let state = game::fold(&line, line.main_line_end()).unwrap();
            assert_eq!(
                reached,
                all_in_hand(&cards, &state, names),
                "node {node}, {names:?}"
            );
        }
    }
    assert!(count >= NODES.len(), "{count} lines");
}

/// A small seeded random source for the sampled play.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % n
    }

    fn take(&mut self, mut from: Vec<Print>, n: usize) -> Vec<Print> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.push(from.swap_remove(self.below(from.len())));
        }
        out
    }

    /// A number in [0, 1).
    fn unit(&mut self) -> f64 {
        self.below(1 << 30) as f64 / (1u64 << 30) as f64
    }

    /// One of the outcomes, each as likely as its chance.
    fn pick(&mut self, outcomes: Vec<(Outcome, f64)>) -> Outcome {
        let mut left = self.unit();
        let last = outcomes.len() - 1;
        for (i, (outcome, p)) in outcomes.into_iter().enumerate() {
            left -= p;
            if left < 0.0 || i == last {
                return outcome;
            }
        }
        unreachable!("a chance has an outcome")
    }
}

fn copies(contents: &Contents) -> Vec<Print> {
    contents
        .iter()
        .flat_map(|(p, n)| std::iter::repeat_n(p.clone(), *n as usize))
        .collect()
}

/// A chance step's outcome drawn at random from what the player knew: for a draw from a deck
/// they don't know, the prizes first (a split of the pool by its weight, the chance's
/// `Prizes` outcomes), the deck the rest, then the draw comes off it; else `count` of the
/// pool.
fn sample(chance: &Chance, rng: &mut Rng) -> Outcome {
    match chance.kind {
        ChanceKind::CoinFlip => Outcome::Coin(if rng.below(2) == 0 {
            Coin::Heads
        } else {
            Coin::Tails
        }),
        ChanceKind::TakePrizes { .. } => unreachable!("the solver takes prizes unseen"),
        ChanceKind::Cards { count, player } => {
            let deck = match &chance.unknown {
                None => copies(&chance.pool),
                Some(unknown) => {
                    let split = Chance {
                        kind: ChanceKind::Prizes {
                            player,
                            count: unknown.prizes,
                        },
                        ..chance.clone()
                    };
                    let Outcome::Cards(prized) = rng.pick(split.outcomes()) else {
                        unreachable!("prizes are cards")
                    };
                    let mut deck = copies(&chance.pool);
                    for p in &prized {
                        let i = deck.iter().position(|m| m == p).unwrap();
                        deck.swap_remove(i);
                    }
                    deck
                }
            };
            Outcome::Cards(rng.take(deck, count as usize))
        }
        ChanceKind::Prizes { .. } if chance.unknown.is_some() => rng.pick(chance.outcomes()),
        ChanceKind::Prizes { count, .. } => Outcome::Cards(rng.take(copies(&chance.pool), count as usize)),
    }
}

fn sorted(outcome: &Outcome) -> Outcome {
    match outcome {
        Outcome::Cards(prints) => {
            let mut prints = prints.clone();
            prints.sort();
            Outcome::Cards(prints)
        }
        coin => coin.clone(),
    }
}

/// One game played from the node following the tree: its command at each decision, and at
/// each chance step a random outcome. Whether the goal holds at the end, from the board.
fn play(cards: &Cards, tree: &LineTree, names: &[&str], rng: &mut Rng) -> bool {
    let mut s = Session::at(cards, tree.record.clone(), tree.node, None, rng.0).unwrap();
    let mut step = &tree.root;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                s.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                s.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { outcomes, no_way, .. } => {
                let Pause::Chance(chance) = s.pause() else {
                    panic!("no chance here");
                };
                let drawn = sorted(&sample(chance, rng));
                let Some(branch) = outcomes.iter().find(|b| sorted(&b.outcome) == drawn) else {
                    // An outcome the tree has no way to the goal from.
                    assert!(no_way.is_some(), "{drawn:?} isn't in the tree");
                    return false;
                };
                s.call(branch.outcome.clone()).unwrap();
                step = branch.next.as_ref().expect("every outcome expanded");
            }
            LineStep::End { .. } => return all_in_hand(cards, s.state(), names),
        }
    }
}

/// Sampled play from the node following the tree, against its number.
fn sampled_agrees(cards: &Cards, record: &Record, node: usize, names: &[&str]) -> f64 {
    // Alike cards off: the sampled play tells outcomes apart by print, and with alike cards one
    // outcome stands for others of the same classes. The odds are the same either way.
    let speed_ups = SpeedUps {
        alike_cards: false,
        ..SpeedUps::ALL
    };
    let tree = tree(cards, record, node, names, speed_ups, Expand::ALL);
    let odds = tree.root.odds();
    let goal = in_hand_all(names);
    let (all, _) = odds_with(cards, record, Some(node), &goal, Horizon::ThisTurn, SpeedUps::ALL).unwrap();
    assert_eq!(all, GoalOdds::Odds { odds });
    let games = 4000;
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let reached = (0..games).filter(|_| play(cards, &tree, names, &mut rng)).count();
    let sampled = reached as f64 / games as f64;
    let error = (odds * (1.0 - odds) / games as f64).sqrt();
    assert!(
        (sampled - odds).abs() <= 4.0 * error,
        "node {node}, {names:?}: sampled {sampled} vs {odds} (error {error:.4})"
    );
    odds
}

#[test]
fn sampled_play_following_the_tree_agrees_with_its_number() {
    let cards = cards();
    // Real nodes, where these decks' few supported cards make every line sure.
    let record = import_log(&cards, GAME);
    for (node, names) in NODES {
        sampled_agrees(&cards, &record, node, names);
    }
    // The solver's tiny deck at your turn 1 (fixture `solver-tiny-deck.json`): only Ultra Ball
    // finds Mega Lucario ex, when one of the 2 cards left in the deck after the 6 prizes is
    // one: 1 − C(6,2)/C(8,2) = 13/28.
    let record =
        Record::from_json(&std::fs::read_to_string("tests/fixtures/solver-tiny-deck.json").unwrap()).unwrap();
    let odds = sampled_agrees(&cards, &record, record.nodes.len() - 1, &["Mega Lucario ex"]);
    assert!((odds - 13.0 / 28.0).abs() < 1e-9, "{odds}");
}

/// The cost of the tree over the odds alone, in release:
/// `cargo test --release --test solver_line_tree timing -- --ignored --nocapture`. NODE and
/// GOAL (names, comma-separated) pick one node and goal; by default, `NODES` and turn 16.
#[test]
#[ignore]
fn timing_of_the_tree_on_real_nodes() {
    let cards = cards();
    let record = import_log(&cards, GAME);
    let picked = std::env::var("NODE").ok().and_then(|n| n.parse().ok());
    let goal_names = std::env::var("GOAL").unwrap_or("Solrock,Riolu".into());
    let mut cases: Vec<(usize, Vec<&str>)> = match picked {
        Some(node) => vec![(node, goal_names.split(',').collect())],
        None => NODES.iter().map(|(n, names)| (*n, names.to_vec())).collect(),
    };
    if picked.is_none() {
        cases.push((137, vec!["Solrock", "Riolu"]));
    }
    for (node, names) in cases {
        let goal = in_hand_all(&names);
        let start = Instant::now();
        let (odds, stats) = odds_with(
            &cards,
            &record,
            Some(node),
            &goal,
            Horizon::ThisTurn,
            SpeedUps::ALL,
        )
        .unwrap();
        let alone = start.elapsed();
        let positions = stats.positions;
        let start = Instant::now();
        let (answer, stats) = line_tree_with(
            &cards,
            &record,
            Some(node),
            &goal,
            Horizon::ThisTurn,
            SpeedUps::ALL,
            Expand::SHOWN,
        )
        .unwrap();
        let took = start.elapsed();
        let GoalAnswer::Odds { tree, .. } = answer else {
            eprintln!("node {node}, {names:?}: already true");
            continue;
        };
        let json = serde_json::to_string(&tree.root).unwrap();
        eprintln!(
            "node {node}, {names:?}: {odds:?}; alone {alone:?}, {positions} positions; with the tree {took:?}, {} positions, {} lines, {} KB of tree (the record {} KB)",
            stats.positions,
            lines(&tree).len(),
            json.len() / 1024,
            tree.record.to_json().len() / 1024
        );
    }
}

/// Node 26 of the Lucario sample as the replay counts them (from 1): your turn 1 going
/// second, before Lillie's Determination, with Fighting Gong in hand (ticket M6 21).
const BEFORE_LILLIES: usize = 25;

#[test]
#[ignore = "M6 23: only the exact search tells the two apart, and it's too big here until then"]
fn at_node_26_riolu_in_hand_has_a_line_through_fighting_gong() {
    // Fighting Gong first misses only when all 3 Riolu are prized (about 0.1%), and Lillie's
    // Determination is still there after it; Lillie's first misses more often (about 0.7%: 8
    // cards with none of the outs). Every estimate's samples hit with both, so it rates both
    // 100% and shows Lillie's: the exact search must answer.
    let cards = cards();
    let record = import_log(&cards, GAME);
    let tree = tree(
        &cards,
        &record,
        BEFORE_LILLIES,
        &["Riolu"],
        SpeedUps::ALL,
        Expand::SHOWN,
    );
    let state = game::fold(&record, Some(BEFORE_LILLIES)).unwrap();
    let LineStep::Command {
        command: Command::PlayCard { card },
        ..
    } = &tree.root
    else {
        panic!("{:?}", tree.root);
    };
    let played = state.print_of(*card).and_then(|p| cards.of_print(p)).unwrap();
    assert_eq!(played.name, "Fighting Gong");
}
