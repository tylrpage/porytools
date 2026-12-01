//! Goal parts about the board (tickets M6 12 and 13): Can attack, Energy attached, In play.
//! Expected values come from the rules and card text: hand-made boards worked out by hand,
//! and brute forces over tiny decks that share no code with the solver.

use super::*;
use crate::engine::{Command, Session};
use crate::game::Id;
use crate::game::action::ConditionKind;

const FIRE: &str = "MEE-10"; // Basic Fire Energy

fn can_attack(pokemon: &str, attack: &str) -> Goal {
    Goal::CanAttack {
        pokemon: name(pokemon),
        attack: attack.into(),
    }
}

fn energy_attached(pokemon: &str, energy: Option<&str>, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: name(pokemon),
        energy: energy.map(String::from),
        at_least,
    }
}

fn answer_at(record: &Record, node: Option<usize>, goal: &Goal) -> GoalOdds {
    odds(cards(), record, node, goal, Horizon::ThisTurn).unwrap()
}

fn active(s: &Session) -> Id {
    s.state().players[0].active.as_ref().unwrap().stack[0]
}

fn benched(s: &Session, i: usize) -> Id {
    s.state().players[0].bench[i].stack[0]
}

/// Attaches the first card of `energy` in your hand onto your Pokémon `onto`.
fn attach(s: &mut Session, energy: &str, onto: Id) {
    let card = crate::cards::testing::in_hand(s, energy)[0];
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
}

fn riolu_deck() -> Contents {
    vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4), (FIGHTING.into(), 52)]
}

// Can attack.

#[test]
fn going_first_on_turn_1_can_attack_still_counts_when_everything_else_is_ready() {
    // Makuhita Active, Fighting in hand: attaching pays Corkscrew Punch {F}; the going-first
    // turn 1 rule is the only thing stopping it, and the goal ignores it. Confront {F}{F}
    // needs a second Energy this turn: no.
    let hand = [
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let s = your_turn_1(riolu_deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    let at = record.main_line_end();
    assert_eq!(odds_at(record, at, &can_attack(MAKUHITA, "Corkscrew Punch")), 1.0);
    assert_eq!(odds_at(record, at, &can_attack(MAKUHITA, "Confront")), 0.0);
}

#[test]
fn can_attack_needs_the_named_pokemon_active() {
    // Makuhita with {F} attached is ready to Corkscrew Punch; no Riolu is in play or in hand.
    let s = attacker_ready(MAKUHITA, FIGHTING, 1);
    let record = s.record();
    let at = record.main_line_end();
    assert_eq!(
        answer_at(record, at, &can_attack(MAKUHITA, "Corkscrew Punch")),
        GoalOdds::AlreadyTrue
    );
    assert_eq!(odds_at(record, at, &can_attack(RIOLU, "Accelerating Stab")), 0.0);
}

#[test]
fn a_paralyzed_or_asleep_active_fails_can_attack() {
    // Makuhita with {F} attached, this turn's Energy already attached, nothing on the Bench
    // or in hand to switch it out.
    let ready = attacker_ready(MAKUHITA, FIGHTING, 1);
    let goal = can_attack(MAKUHITA, "Corkscrew Punch");
    for condition in [ConditionKind::Paralyzed, ConditionKind::Asleep] {
        let s = with_conditions(&ready, active(&ready), &[condition]);
        let record = s.record();
        assert_eq!(
            odds_at(record, record.main_line_end(), &goal),
            0.0,
            "{condition:?}"
        );
    }
    // Confused doesn't stop an attack (its coin flip is part of attacking).
    let s = with_conditions(&ready, active(&ready), &[ConditionKind::Confused]);
    let record = s.record();
    assert_eq!(
        answer_at(record, record.main_line_end(), &goal),
        GoalOdds::AlreadyTrue
    );
}

#[test]
fn a_cost_one_short_fails_can_attack() {
    // Makuhita with {F} attached and this turn's Energy already attached: Confront {F}{F} is
    // one Energy short.
    let s = attacker_ready(MAKUHITA, FIGHTING, 1);
    let record = s.record();
    assert_eq!(
        odds_at(record, record.main_line_end(), &can_attack(MAKUHITA, "Confront")),
        0.0
    );
}

/// Going second, Riolu Active and Makuhita on the Bench, at your turn 3's commands with
/// Fighting in hand: Riolu has `on_riolu` {F} attached, Makuhita one.
fn riolu_then_makuhita(on_riolu: usize) -> Session<'static> {
    let hand = [RIOLU, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(riolu_deck(), &hand, 1, &[FIGHTING; 6], FIGHTING);
    for turn in 0..=on_riolu {
        if turn > 0 {
            next_turn(&mut s, FIGHTING);
        }
        let onto = if turn < on_riolu {
            active(&s)
        } else {
            benched(&s, 0)
        };
        attach(&mut s, FIGHTING, onto);
    }
    next_turn(&mut s, FIGHTING);
    s
}

#[test]
fn a_line_that_retreats_into_the_pokemon_and_attaches_reaches_can_attack() {
    // Riolu's Retreat Cost is 2: retreating with its {F}{F} puts Makuhita (with {F}) Active,
    // and attaching the Fighting in hand pays Confront {F}{F}.
    let s = riolu_then_makuhita(2);
    let record = s.record();
    let at = record.main_line_end();
    assert_eq!(odds_at(record, at, &can_attack(MAKUHITA, "Confront")), 1.0);
}

#[test]
fn a_retreat_that_spends_the_energy_needed_doesnt_reach_can_attack() {
    // Riolu has one {F}: retreating takes this turn's attach too (onto Riolu), so Makuhita
    // comes in with its one {F}: Corkscrew Punch, not Confront.
    let s = riolu_then_makuhita(1);
    let record = s.record();
    let at = record.main_line_end();
    assert_eq!(odds_at(record, at, &can_attack(MAKUHITA, "Corkscrew Punch")), 1.0);
    assert_eq!(odds_at(record, at, &can_attack(MAKUHITA, "Confront")), 0.0);
}

// Energy attached, against a brute force. The tiny deck: 3 Riolu, 3 Makuhita (Basic
// Pokémon), 5 Basic Fighting Energy (provides {F}), 5 Basic Fire Energy (provides {R}).
// Going second; on your turn 1 you drew Fire and attached a Fire to your Active Riolu. From
// before your turn 2's draw: in hand 2 Riolu and 4 Fire; unseen 3 Makuhita and 5 Fighting.
// One Energy attached a turn; Basics go to the Bench (5 at most). Retreating only discards
// Energy, so it's left out.

const ENERGY_DECK: [(&str, u32); 4] = [(RIOLU, 3), (MAKUHITA, 3), (FIGHTING, 5), (FIRE, 5)];

/// A Pokémon in play for the brute force: its name and what its Energy provides.
#[derive(Clone)]
struct Mon {
    name: &'static str,
    energy: Vec<&'static str>,
}

type BoardCheck = Box<dyn Fn(&[Mon]) -> bool>;

fn provides(print: &str) -> &'static str {
    match print {
        FIGHTING => "Fighting",
        FIRE => "Fire",
        _ => unreachable!(),
    }
}

fn pokemon_name(print: &str) -> &'static str {
    match print {
        RIOLU => "Riolu",
        MAKUHITA => "Makuhita",
        _ => unreachable!(),
    }
}

/// Whether the best play from this hand and board reaches the goal.
fn energy_best(hand: &Bag, board: &[Mon], attached: bool, goal: &dyn Fn(&[Mon]) -> bool) -> bool {
    if goal(board) {
        return true;
    }
    for &c in hand.keys() {
        let rest = without(hand, c);
        let reached = match c {
            RIOLU | MAKUHITA if board.len() < 6 => {
                let mut next = board.to_vec();
                next.push(Mon {
                    name: pokemon_name(c),
                    energy: Vec::new(),
                });
                energy_best(&rest, &next, attached, goal)
            }
            FIGHTING | FIRE if !attached => (0..board.len()).any(|i| {
                let mut next = board.to_vec();
                next[i].energy.push(provides(c));
                energy_best(&rest, &next, true, goal)
            }),
            _ => false,
        };
        if reached {
            return true;
        }
    }
    false
}

/// At least `n` Energy providing `energy` (any, with none) on one Pokémon named `pokemon`.
fn has_energy(board: &[Mon], pokemon: &str, energy: Option<&str>, n: usize) -> bool {
    board.iter().any(|m| {
        m.name == pokemon
            && m.energy
                .iter()
                .filter(|e| energy.is_none_or(|t| **e == t))
                .count()
                >= n
    })
}

fn energy_goals() -> Vec<(Goal, BoardCheck)> {
    vec![
        (
            energy_attached(RIOLU, Some("Fighting"), 1),
            Box::new(|b| has_energy(b, "Riolu", Some("Fighting"), 1)),
        ),
        (
            energy_attached(RIOLU, None, 2),
            Box::new(|b| has_energy(b, "Riolu", None, 2)),
        ),
        (
            energy_attached(RIOLU, None, 3),
            Box::new(|b| has_energy(b, "Riolu", None, 3)),
        ),
        (
            energy_attached(RIOLU, Some("Fire"), 2),
            Box::new(|b| has_energy(b, "Riolu", Some("Fire"), 2)),
        ),
        (
            energy_attached(MAKUHITA, None, 1),
            Box::new(|b| has_energy(b, "Makuhita", None, 1)),
        ),
        (
            energy_attached(MAKUHITA, Some("Fighting"), 1),
            Box::new(|b| has_energy(b, "Makuhita", Some("Fighting"), 1)),
        ),
        (
            Goal::And {
                parts: vec![
                    energy_attached(RIOLU, Some("Fire"), 2),
                    energy_attached(MAKUHITA, None, 1),
                ],
            },
            Box::new(|b| has_energy(b, "Riolu", Some("Fire"), 2) && has_energy(b, "Makuhita", None, 1)),
        ),
        (
            Goal::Or {
                parts: vec![
                    energy_attached(RIOLU, Some("Fighting"), 1),
                    energy_attached(MAKUHITA, Some("Fire"), 1),
                ],
            },
            Box::new(|b| {
                has_energy(b, "Riolu", Some("Fighting"), 1) || has_energy(b, "Makuhita", Some("Fire"), 1)
            }),
        ),
    ]
}

#[test]
fn energy_attached_counts_typed_and_any_energy_as_brute_force_does_on_a_tiny_deck() {
    let deck: Contents = ENERGY_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let hand = [RIOLU, FIRE, FIRE, RIOLU, RIOLU, FIRE, FIRE];
    let prizes = [MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &prizes, FIRE);
    let riolu = active(&s);
    attach(&mut s, FIRE, riolu);
    next_turn(&mut s, MAKUHITA);
    let record = s.record();
    let before = Some(record.nodes.len() - 2);

    let in_hand = bag(&[RIOLU, RIOLU, FIRE, FIRE, FIRE, FIRE]);
    let board = vec![Mon {
        name: "Riolu",
        energy: vec!["Fire"],
    }];
    let unseen = bag(&[
        MAKUHITA, MAKUHITA, MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ]);
    for (goal, check) in energy_goals() {
        // No search: the draw is any unseen card alike.
        let brute: f64 = unseen
            .iter()
            .map(|(&c, &n)| {
                let reached = energy_best(&with(&in_hand, c), &board, false, &*check);
                n as f64 / size(&unseen) as f64 * if reached { 1.0 } else { 0.0 }
            })
            .sum();
        let solved = odds_at(record, before, &goal);
        assert!(close(solved, brute), "{goal:?}: {solved} vs {brute}");
    }
    // Worked by hand: Fighting on Riolu needs the draw to be Fighting (5 of 8).
    let solved = odds_at(record, before, &energy_attached(RIOLU, Some("Fighting"), 1));
    assert!(close(solved, 5.0 / 8.0), "{solved}");
}
