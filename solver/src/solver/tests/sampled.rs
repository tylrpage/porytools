//! Estimates (ticket M6 20): past the position cap, chance steps with many outcomes are
//! searched over outcomes drawn by their chance. On goals small enough to search exactly, the
//! exact odds (checked against brute force and the plain search by the other tests) lie inside
//! the estimate's margin about as often as its 95% says, over many seeds; the same seed gives
//! the same answer; and the tree marks its sampled steps, each line still a branch that passes
//! `check`.

use super::*;
use crate::engine::{Pause, Session};
use crate::game;
use crate::solver::{
    Expand, GoalAnswer, Going, LineStep, Opened, Question, Sampling, answer, line_tree_going_with, open,
};

const LILLIES_DETERMINATION: &str = "MEG-119";

/// One goal from a node: the exact odds' question, and how to estimate it.
struct Case {
    record: Record,
    node: Option<usize>,
    goal: Goal,
    horizon: Horizon,
    going: Option<Going>,
}

impl Case {
    fn question(&self, sampling: Option<Sampling>) -> Question<'_> {
        Question {
            cards: cards(),
            record: &self.record,
            node: self.node,
            goal: &self.goal,
            horizon: self.horizon,
            going: self.going,
            speed_ups: SpeedUps::ALL,
            expand: Expand::ALL,
            sampling,
        }
    }

    fn exact(&self) -> f64 {
        let q = self.question(None);
        let (answer, _) = line_tree_going_with(
            q.cards,
            q.record,
            q.node,
            q.goal,
            q.horizon,
            q.going,
            q.speed_ups,
            q.expand,
        )
        .unwrap();
        match answer {
            GoalAnswer::Odds { odds, margin, .. } => {
                assert_eq!(margin, None, "the exact answer has no margin");
                odds
            }
            GoalAnswer::AlreadyTrue => panic!("already true"),
        }
    }

    fn estimate(&self, sampling: Sampling) -> GoalAnswer {
        answer(&self.question(Some(sampling)), u64::MAX).unwrap().0
    }
}

/// Lillie's Determination going second (its draw of 6 has many outcomes), with blank
/// Trainers: odds strictly between 0 and 1.
fn lillies_cases() -> Vec<Case> {
    let deck: Contents = TRAINER_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let s = your_turn_1_going_second(deck, &TRAINER_HAND, 0, &TRAINER_PRIZES, LILLIES_DETERMINATION);
    trainer_goals()
        .into_iter()
        .map(|goal| Case {
            record: s.record().clone(),
            node: s.record().main_line_end(),
            goal,
            horizon: Horizon::ThisTurn,
            going: None,
        })
        .collect()
}

/// From node 0, the opening hand (after mulligans) and the draws as chances.
fn setup_cases() -> Vec<Case> {
    let deck: Contents = [(MAKUHITA, 3), (HARIYAMA, 2), (FIGHTING, 15)]
        .iter()
        .map(|(p, n)| (p.to_string(), *n))
        .collect();
    let record = Session::new_game_from_your_view(cards(), deck, 7)
        .record()
        .clone();
    [Going::First, Going::Second]
        .into_iter()
        .map(|going| Case {
            record: record.clone(),
            node: None,
            goal: in_hand(HARIYAMA, 1),
            horizon: Horizon::YourTurn2,
            going: Some(going),
        })
        .collect()
}

/// The tiny deck before its draw: the draw and Ultra Ball's prizes as chances.
fn tiny_cases() -> Vec<Case> {
    let s = your_turn_1(tiny_deck(), &TINY_HAND, 0, &PRIZES_B, FIGHTING);
    tiny_goals()
        .into_iter()
        .map(|(goal, _)| Case {
            record: s.record().clone(),
            // The node before your turn 1's draw.
            node: Some(s.record().nodes.len() - 2),
            goal,
            horizon: Horizon::ThisTurn,
            going: None,
        })
        .collect()
}

fn odds_and_margin(answer: &GoalAnswer) -> (f64, Option<u32>) {
    match answer {
        GoalAnswer::Odds { odds, margin, .. } => (*odds, *margin),
        GoalAnswer::AlreadyTrue => panic!("already true"),
    }
}

#[test]
fn over_many_seeds_the_exact_odds_lie_inside_the_estimates_margin_about_95_percent_of_the_time() {
    let mut inside = 0;
    let mut runs = 0;
    let mut sampled = 0;
    for case in lillies_cases()
        .into_iter()
        .chain(setup_cases())
        .chain(tiny_cases())
    {
        let exact = case.exact();
        let mut error = 0.0;
        let seeds = 100;
        for seed in 0..seeds {
            let sampling = Sampling {
                above: 3,
                samples: 24,
                seed,
            };
            let (odds, margin) = odds_and_margin(&case.estimate(sampling));
            runs += 1;
            let Some(margin) = margin else {
                // Nothing was sampled: then it's the exact answer.
                assert_eq!(odds, exact, "{:?}", case.goal);
                inside += 1;
                continue;
            };
            sampled += 1;
            error += odds - exact;
            if (odds - exact).abs() <= margin as f64 / 100.0 {
                inside += 1;
            }
        }
        // A best-of over noisy estimates leans high: kept small by drawing the same numbers
        // for every option of a decision (each card's place fixed in advance).
        let bias = error / seeds as f64;
        assert!(
            bias.abs() < 0.025,
            "{:?}: off by {bias} on average from {exact}",
            case.goal
        );
    }
    let rate = inside as f64 / runs as f64;
    assert!(sampled * 10 >= runs * 9, "{sampled} of {runs} runs sampled");
    assert!(
        (0.9..=0.995).contains(&rate),
        "inside the margin {rate} of the time"
    );
}

#[test]
fn the_same_seed_gives_the_same_estimate() {
    for case in lillies_cases().into_iter().take(2).chain(setup_cases()) {
        let sampling = Sampling {
            above: 3,
            samples: 24,
            seed: 7,
        };
        let first = case.estimate(sampling);
        assert!(odds_and_margin(&first).1.is_some(), "{:?} sampled", case.goal);
        assert_eq!(case.estimate(sampling), first);
        // Other seeds draw other outcomes.
        let mut others = (8..16).filter(|&seed| case.estimate(Sampling { seed, ..sampling }) != first);
        assert!(others.next().is_some(), "{:?}", case.goal);
    }
}

/// Walks a tree beside a session playing its moves: each sampled step's counts add up to its
/// draws, and each line, written as a branch of the record, passes `check` and ends with the
/// goal's check from its board. With how many sampled steps it met.
fn walk(case: &Case, step: &LineStep, s: &Session) -> usize {
    match step {
        LineStep::Command { command, next, .. } => {
            let mut after = s.clone();
            after
                .submit(command.clone())
                .expect("the tree's command is legal");
            walk(case, next, &after)
        }
        LineStep::Choice { picks, next, .. } => {
            let mut after = s.clone();
            after.answer(picks).expect("the tree's answer is allowed");
            walk(case, next, &after)
        }
        LineStep::Chance {
            outcomes,
            no_way,
            samples,
            ..
        } => {
            assert!(matches!(s.pause(), Pause::Chance(_)));
            let mut met = 0;
            if let Some(n) = samples {
                met += 1;
                let counted: u32 = outcomes.iter().map(|o| o.count.expect("a count")).sum::<u32>()
                    + no_way.map_or(0, |o| (o.chance * *n as f64).round() as u32);
                assert_eq!(counted, *n, "the draws' counts add up");
            } else {
                assert!(outcomes.iter().all(|o| o.count.is_none()));
            }
            for branch in outcomes {
                let mut after = s.clone();
                after.call(branch.outcome.clone()).expect("a possible outcome");
                met += walk(case, branch.next.as_ref().expect("expanded"), &after);
            }
            met
        }
        LineStep::End { reached } => {
            let line = s.record();
            assert_eq!(game::check(line), Vec::new());
            let state = game::fold(line, line.main_line_end()).unwrap();
            let opened = open(
                cards(),
                line,
                line.main_line_end(),
                &case.goal,
                case.horizon,
                case.going,
                SpeedUps::NONE,
                1,
            );
            // The goal's check: it holds there, or it doesn't and the line can't go on.
            let holds = matches!(opened, Ok(Opened::AlreadyTrue));
            if *reached {
                assert!(holds || state.turn > 0, "the line reaches the goal");
            }
            0
        }
    }
}

#[test]
fn an_estimates_tree_marks_its_sampled_steps_and_its_lines_pass_check() {
    for case in lillies_cases().into_iter().take(3).chain(setup_cases()) {
        let sampling = Sampling {
            above: 3,
            samples: 12,
            seed: 0,
        };
        let GoalAnswer::Odds { tree, .. } = case.estimate(sampling) else {
            panic!("already true");
        };
        let q = case.question(None);
        let Opened::Search(_, s) = open(
            q.cards,
            q.record,
            q.node,
            q.goal,
            q.horizon,
            q.going,
            q.speed_ups,
            u64::MAX,
        )
        .unwrap() else {
            panic!("already true");
        };
        // Each case's first chance step (a draw or the prizes) has more than 3 outcomes, so
        // it's sampled, whatever the seed.
        let met = walk(&case, &tree.root, &s);
        assert!(met >= 1, "{:?}: {met} sampled steps", case.goal);
    }
}

#[test]
fn sampled_draws_from_a_deck_with_uneven_prize_weights_come_as_often_as_their_chance() {
    // Lillie's Determination shuffles 3 Riolu and 3 Fighting back and draws 8 with 2 Riolu
    // and 4 Fighting among them, so both prints' prize weights are uneven; then the next draw
    // for turn, sampled the way an estimate does, against its exact chances.
    let deck: Contents = [
        (MAKUHITA, 3),
        (RIOLU, 4),
        (FIGHTING, 7),
        (LILLIES_DETERMINATION, 2),
        (HARIYAMA, 3),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [
        MAKUHITA,
        LILLIES_DETERMINATION,
        RIOLU,
        RIOLU,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let prizes = [
        MAKUHITA,
        FIGHTING,
        FIGHTING,
        LILLIES_DETERMINATION,
        HARIYAMA,
        HARIYAMA,
    ];
    let s = your_turn_1_going_second(deck, &hand, 0, &prizes, RIOLU);
    let mut s = crate::cards::testing::as_you_saw_it(&s, 0);
    let lillie = crate::cards::testing::in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(crate::engine::Command::PlayCard { card: lillie })
        .unwrap();
    let drawn = [
        HARIYAMA, RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, MAKUHITA, FIGHTING,
    ];
    s.call(crate::engine::Outcome::Cards(prints(&drawn))).unwrap();
    s.submit(crate::engine::Command::EndTurn).unwrap();
    let Pause::Chance(chance) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert!(chance.unknown.as_ref().is_some_and(|u| !u.weights.0.is_empty()));

    let samples = 40_000;
    let mut seen: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    for j in 0..samples {
        let crate::engine::Outcome::Cards(cards) = crate::solver::draw_in_order(&chance, 7, j, 0) else {
            panic!("cards");
        };
        *seen.entry(cards[0].clone()).or_default() += 1;
    }
    for (outcome, p) in chance.outcomes() {
        let crate::engine::Outcome::Cards(cards) = outcome else {
            panic!("cards");
        };
        let share = seen.get(&cards[0]).copied().unwrap_or(0) as f64 / samples as f64;
        // About 4 standard errors at 40,000 samples.
        assert!((share - p).abs() < 0.01, "{cards:?}: sampled {share}, exact {p}");
    }
}
