//! Goal parts about the board (tickets M6 12 and 13): Can attack, Energy attached, In play.
//! Expected values come from the rules and card text: hand-made boards worked out by hand,
//! and brute forces over tiny decks that share no code with the solver.

use super::*;
use crate::engine::{Command, Session};
use crate::game::Id;
use crate::game::action::ConditionKind;
use crate::solver::Place;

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
fn a_lockout_from_last_turns_attack_fails_can_attack() {
    // Going first: Riolu (ASC-112) with {F} on turn 1; on turn 2 it evolves into Mega Lucario
    // ex, a second {F}, and uses Mega Brave ("During your next turn, this Pokémon can't use
    // Mega Brave"). At your turn 3 nothing in hand can move it to the Bench: Mega Brave can't
    // be used this turn, though its cost is paid. The turn after, it can.
    const RIOLU_ASC: &str = "ASC-112";
    let deck = vec![
        (RIOLU_ASC.into(), 4),
        (MEGA_LUCARIO_EX.into(), 4),
        (FIGHTING.into(), 52),
    ];
    let hand = [
        RIOLU_ASC,
        MEGA_LUCARIO_EX,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let mut s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let lucario = active(&s);
    attach(&mut s, FIGHTING, lucario);
    next_turn(&mut s, FIGHTING);
    let card = crate::cards::testing::in_hand(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: lucario }).unwrap();
    attach(&mut s, FIGHTING, lucario);
    attack(&mut s, 1);
    s.call(crate::engine::Outcome::Cards(prints(&[FIGHTING])))
        .unwrap();
    let goal = can_attack(MEGA_LUCARIO_EX, "Mega Brave");
    let record = s.record();
    assert_eq!(odds_at(record, record.main_line_end(), &goal), 0.0);
    next_turn(&mut s, FIGHTING);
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

// Energy attached and Can attack with Special Energy (ticket M6b 01, `docs/engine.md`,
// "Provides"): Growing Grass Energy (POR-86) provides {G}, Mist Energy (TEF-161) {C}. A type
// counts units that pay it (Colorless counts for none); Any counts Energy cards.

const GROWING_GRASS: &str = "POR-86";
const MIST: &str = "TEF-161";

#[test]
fn energy_attached_counts_a_special_energys_units_by_type_and_cards_for_any() {
    // Riolu with Growing Grass and then Mist attached, this turn's attachment used.
    let s = with_attached(RIOLU, &[], &[GROWING_GRASS, MIST]);
    let record = s.record();
    let at = record.main_line_end();
    let already = |goal: &Goal| answer_at(record, at, goal) == GoalOdds::AlreadyTrue;
    assert!(already(&energy_attached(RIOLU, Some("Grass"), 1)));
    assert!(already(&energy_attached(RIOLU, None, 2)));
    // Mist's Colorless unit is no Fighting, and only one unit is Grass.
    assert_eq!(
        odds_at(record, at, &energy_attached(RIOLU, Some("Fighting"), 1)),
        0.0
    );
    assert_eq!(
        odds_at(record, at, &energy_attached(RIOLU, Some("Grass"), 2)),
        0.0
    );
}

#[test]
fn a_special_energy_in_hand_can_meet_energy_attached_and_can_attack() {
    // Riolu SCR-81 (Punch {F}{C}) Active with {F} attached from your turn 1; at your turn 2,
    // Growing Grass and Mist in hand and this turn's attachment unused. Attaching either pays
    // Punch's {C}; Growing Grass makes Grass ≥ 1; either makes Any ≥ 2; neither is Fighting.
    const PUNCH_RIOLU: &str = "SCR-81";
    let hand = [
        PUNCH_RIOLU,
        FIGHTING,
        GROWING_GRASS,
        MIST,
        MAKUHITA,
        MAKUHITA,
        MAKUHITA,
    ];
    let deck: Contents = vec![
        (PUNCH_RIOLU.into(), 1),
        (FIGHTING.into(), 1),
        (GROWING_GRASS.into(), 1),
        (MIST.into(), 1),
        (MAKUHITA.into(), 56),
    ];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[MAKUHITA; 6], MAKUHITA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, MAKUHITA);
    let record = s.record();
    let at = record.main_line_end();
    assert_eq!(odds_at(record, at, &can_attack(PUNCH_RIOLU, "Punch")), 1.0);
    assert_eq!(
        odds_at(record, at, &energy_attached(PUNCH_RIOLU, Some("Grass"), 1)),
        1.0
    );
    assert_eq!(odds_at(record, at, &energy_attached(PUNCH_RIOLU, None, 2)), 1.0);
    assert_eq!(
        odds_at(record, at, &energy_attached(PUNCH_RIOLU, Some("Fighting"), 2)),
        0.0
    );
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

// In play.

const ABRA: &str = "MEG-54"; // Basic
const STAGE_2: &str = BLANK_STAGE_2; // test-only, evolves from Kadabra, no Ability
const RARE_CANDY: &str = "MEG-125";
const RISKY_RUINS: &str = "MEG-127"; // Stadium
const PSYCHIC: &str = "MEE-5"; // Basic Psychic Energy

fn in_play(prints: &[&str], at_least: u32, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: prints.iter().map(|p| name(p)).collect(),
            prints: Vec::new(),
        },
        at_least,
        place,
    }
}

/// Going second, at your turn 2 with a Stage 2 drawn: Abra Active since your turn 1, Rare
/// Candy in hand. Unseen before the draw: 60 − 7 − 1 = 52, 4 of them the Stage 2.
fn abra_and_rare_candy() -> Session<'static> {
    let deck = vec![
        (ABRA.into(), 4),
        (STAGE_2.into(), 4),
        (RARE_CANDY.into(), 4),
        (PSYCHIC.into(), 48),
    ];
    let hand = [ABRA, RARE_CANDY, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC, PSYCHIC];
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[PSYCHIC; 6], PSYCHIC);
    next_turn(&mut s, STAGE_2);
    s
}

#[test]
fn rare_candy_in_hand_and_a_stage_2_in_play_give_different_answers() {
    // Before the draw: drawing the Stage 2, Rare Candy evolves Abra into it, and playing Rare
    // Candy takes it out of your hand.
    let s = abra_and_rare_candy();
    let record = s.record();
    let before = Some(record.nodes.len() - 2);
    assert_eq!(
        answer_at(record, before, &in_hand(RARE_CANDY, 1)),
        GoalOdds::AlreadyTrue
    );
    let alakazam = odds_at(record, before, &in_play(&[STAGE_2], 1, Place::InPlay));
    assert!(close(alakazam, 4.0 / 52.0), "{alakazam}");
    let both = Goal::And {
        parts: vec![in_hand(RARE_CANDY, 1), in_play(&[STAGE_2], 1, Place::InPlay)],
    };
    assert_eq!(odds_at(record, before, &both), 0.0);
}

#[test]
fn an_evolved_pokemon_counts_by_its_top_card_only() {
    // After the draw: Rare Candy makes your Active Abra the Stage 2, and then it's no longer
    // an Abra.
    let s = abra_and_rare_candy();
    let record = s.record();
    let at = record.main_line_end();
    assert_eq!(odds_at(record, at, &in_play(&[STAGE_2], 1, Place::Active)), 1.0);
    let both = Goal::And {
        parts: vec![
            in_play(&[ABRA], 1, Place::InPlay),
            in_play(&[STAGE_2], 1, Place::InPlay),
        ],
    };
    assert_eq!(odds_at(record, at, &both), 0.0);
}

// In play against a brute force. The tiny deck: 3 Dreepy, 2 Makuhita (Basic Pokémon), 2
// Drakloak (Stage 1 from Dreepy), 3 Dragapult ex (Stage 2 from Drakloak), 3 Rare Candy, 3 Risky
// Ruins (a Stadium). Drakloak's Recon Directive and Risky Ruins' text have no effect in the
// engine yet, so they're blank here too (not Abra's line: Kadabra's Psychic Draw has a card
// file now). Going second, Dreepy Active and Dreepy on the Bench since setup; you drew
// Dragapult ex for your turn 1 and did nothing. From before your turn 2's draw: in hand
// Drakloak, Rare Candy, 2 Dragapult ex, Makuhita, Risky Ruins; unseen Dreepy, Makuhita,
// Drakloak, Dragapult ex, 2 Rare Candy, 2 Risky Ruins. No Energy, so no retreating.
// Rules: Basics to the Bench (5 at most); a Pokémon evolves once a turn, never the turn it
// came into play; Rare Candy puts a Stage 2 from the hand on a Basic the same way; one
// Stadium a turn, not while one of the same name is in play.

const DREEPY: &str = "ASC-158"; // Basic
const DRAKLOAK: &str = "ASC-159"; // Stage 1, evolves from Dreepy
const DRAGAPULT_EX: &str = "ASC-160"; // Stage 2, evolves from Drakloak

const IN_PLAY_DECK: [(&str, u32); 6] = [
    (DREEPY, 3),
    (MAKUHITA, 2),
    (DRAKLOAK, 2),
    (DRAGAPULT_EX, 3),
    (RARE_CANDY, 3),
    (RISKY_RUINS, 3),
];

/// The brute force's table: your Pokémon (Active first) by top card, with whether each came
/// into play or evolved this turn, and the Stadium.
#[derive(Clone)]
struct Table {
    mons: Vec<(&'static str, bool)>,
    stadium: Option<&'static str>,
    stadium_played: bool,
}

type TableCheck = Box<dyn Fn(&Table, &Bag) -> bool>;

fn table_best(hand: &Bag, t: &Table, goal: &dyn Fn(&Table, &Bag) -> bool) -> bool {
    if goal(t, hand) {
        return true;
    }
    let evolve = |hand: &Bag, from: &str, to: &'static str| {
        (0..t.mons.len()).any(|i| {
            let (top, fresh) = t.mons[i];
            if top != from || fresh {
                return false;
            }
            let mut next = t.clone();
            next.mons[i] = (to, true);
            table_best(hand, &next, goal)
        })
    };
    hand.keys().any(|&c| {
        let rest = without(hand, c);
        match c {
            DREEPY | MAKUHITA if t.mons.len() < 6 => {
                let mut next = t.clone();
                next.mons.push((c, true));
                table_best(&rest, &next, goal)
            }
            DRAKLOAK => evolve(&rest, DREEPY, DRAKLOAK),
            DRAGAPULT_EX => evolve(&rest, DRAKLOAK, DRAGAPULT_EX),
            RARE_CANDY if rest.contains_key(DRAGAPULT_EX) => {
                evolve(&without(&rest, DRAGAPULT_EX), DREEPY, DRAGAPULT_EX)
            }
            RISKY_RUINS if !t.stadium_played && t.stadium != Some(RISKY_RUINS) => {
                let mut next = t.clone();
                next.stadium = Some(RISKY_RUINS);
                next.stadium_played = true;
                table_best(&rest, &next, goal)
            }
            _ => false,
        }
    })
}

/// How many of these prints are in play at `place`.
fn count_in_play(t: &Table, prints: &[&str], place: Place) -> u32 {
    let cards: Vec<&str> = match place {
        Place::InPlay => t.mons.iter().map(|m| m.0).chain(t.stadium).collect(),
        Place::Active => t.mons.iter().take(1).map(|m| m.0).collect(),
        Place::Bench => t.mons.iter().skip(1).map(|m| m.0).collect(),
    };
    cards.iter().filter(|c| prints.contains(c)).count() as u32
}

fn in_play_goals() -> Vec<(Goal, TableCheck)> {
    const POKEMON: [&str; 4] = [DREEPY, MAKUHITA, DRAKLOAK, DRAGAPULT_EX];
    let n = |b: &Bag, p: &str| b.get(p).copied().unwrap_or(0);
    vec![
        (
            in_play(&[DRAGAPULT_EX], 1, Place::InPlay),
            Box::new(|t, _| count_in_play(t, &[DRAGAPULT_EX], Place::InPlay) >= 1),
        ),
        (
            in_play(&[DRAGAPULT_EX], 2, Place::InPlay),
            Box::new(|t, _| count_in_play(t, &[DRAGAPULT_EX], Place::InPlay) >= 2),
        ),
        (
            in_play(&[DRAGAPULT_EX], 1, Place::Bench),
            Box::new(|t, _| count_in_play(t, &[DRAGAPULT_EX], Place::Bench) >= 1),
        ),
        (
            Goal::And {
                parts: vec![
                    in_play(&[DRAKLOAK], 1, Place::Active),
                    in_play(&[DRAGAPULT_EX], 1, Place::Bench),
                ],
            },
            Box::new(|t, _| {
                count_in_play(t, &[DRAKLOAK], Place::Active) >= 1
                    && count_in_play(t, &[DRAGAPULT_EX], Place::Bench) >= 1
            }),
        ),
        (
            in_play(&POKEMON, 3, Place::Bench),
            Box::new(|t, _| count_in_play(t, &POKEMON, Place::Bench) >= 3),
        ),
        (
            in_play(&[RISKY_RUINS], 1, Place::InPlay),
            Box::new(|t, _| count_in_play(t, &[RISKY_RUINS], Place::InPlay) >= 1),
        ),
        (
            Goal::And {
                parts: vec![in_play(&[RISKY_RUINS], 1, Place::InPlay), in_hand(RISKY_RUINS, 1)],
            },
            Box::new(move |t, h| {
                count_in_play(t, &[RISKY_RUINS], Place::InPlay) >= 1 && n(h, RISKY_RUINS) >= 1
            }),
        ),
        (
            Goal::And {
                parts: vec![
                    in_play(&[DREEPY], 2, Place::InPlay),
                    in_play(&[DRAGAPULT_EX], 1, Place::Active),
                ],
            },
            Box::new(|t, _| {
                count_in_play(t, &[DREEPY], Place::InPlay) >= 2
                    && count_in_play(t, &[DRAGAPULT_EX], Place::Active) >= 1
            }),
        ),
        (
            // A Stadium is in play, never Active.
            Goal::Or {
                parts: vec![
                    in_play(&[DRAKLOAK], 2, Place::InPlay),
                    in_play(&[RISKY_RUINS], 1, Place::Active),
                ],
            },
            Box::new(|t, _| count_in_play(t, &[DRAKLOAK], Place::InPlay) >= 2),
        ),
        (
            Goal::And {
                parts: vec![in_hand(RARE_CANDY, 1), in_play(&[DRAGAPULT_EX], 1, Place::InPlay)],
            },
            Box::new(move |t, h| {
                n(h, RARE_CANDY) >= 1 && count_in_play(t, &[DRAGAPULT_EX], Place::InPlay) >= 1
            }),
        ),
    ]
}

#[test]
fn in_play_active_bench_and_stadium_goals_match_brute_force_on_a_tiny_deck() {
    let deck: Contents = IN_PLAY_DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect();
    let hand = [
        DREEPY,
        DREEPY,
        DRAKLOAK,
        RARE_CANDY,
        DRAGAPULT_EX,
        MAKUHITA,
        RISKY_RUINS,
    ];
    let prizes = [DREEPY, MAKUHITA, DRAKLOAK, DRAGAPULT_EX, RARE_CANDY, RISKY_RUINS];
    let mut s = your_turn_1_going_second(deck, &hand, 1, &prizes, DRAGAPULT_EX);
    next_turn(&mut s, RARE_CANDY);
    let record = s.record();
    let before = Some(record.nodes.len() - 2);

    let in_hand = bag(&[
        DRAKLOAK,
        RARE_CANDY,
        DRAGAPULT_EX,
        DRAGAPULT_EX,
        MAKUHITA,
        RISKY_RUINS,
    ]);
    let table = Table {
        mons: vec![(DREEPY, false), (DREEPY, false)],
        stadium: None,
        stadium_played: false,
    };
    let unseen = bag(&[
        DREEPY,
        MAKUHITA,
        DRAKLOAK,
        DRAGAPULT_EX,
        RARE_CANDY,
        RARE_CANDY,
        RISKY_RUINS,
        RISKY_RUINS,
    ]);
    for (goal, check) in in_play_goals() {
        let brute: f64 = unseen
            .iter()
            .map(|(&c, &n)| {
                let reached = table_best(&with(&in_hand, c), &table, &*check);
                n as f64 / size(&unseen) as f64 * if reached { 1.0 } else { 0.0 }
            })
            .sum();
        let solved = odds_at(record, before, &goal);
        assert!(close(solved, brute), "{goal:?}: {solved} vs {brute}");
    }
    // Worked by hand: two Alakazam need a second Rare Candy (2 of the 8 unseen).
    let solved = odds_at(record, before, &in_play(&[DRAGAPULT_EX], 2, Place::InPlay));
    assert!(close(solved, 2.0 / 8.0), "{solved}");
}

// Can attack with cost modifiers (ticket M6b 02, `docs/engine.md`, "Cost modifiers"):
// Nighttime Mine (ASC-197) makes each Tera Pokémon's attacks cost {C} more; Air Balloon
// (ASC-181) makes its holder's Retreat Cost {C}{C} less.

const NIGHTTIME_MINE: &str = "ASC-197";
const AIR_BALLOON: &str = "ASC-181";

fn play(s: &mut Session, print: &str) {
    let card = crate::cards::testing::in_hand(s, print)[0];
    s.submit(Command::PlayCard { card }).unwrap();
}

#[test]
fn with_nighttime_mine_in_play_a_tera_pokemons_cc_attack_needs_a_third_unit() {
    // The test-only Tera Pokémon (Tera Tackle {C}{C}) with 2 Fighting attached, this turn's
    // attachment used: ready, until Nighttime Mine makes it {C}{C}{C}.
    let mut s = with_attached_and_hand(TERA_POKEMON, &[], &[FIGHTING, FIGHTING], &[NIGHTTIME_MINE]);
    let goal = can_attack(TERA_POKEMON, "Tera Tackle");
    let record = s.record();
    assert_eq!(
        answer_at(record, record.main_line_end(), &goal),
        GoalOdds::AlreadyTrue
    );
    play(&mut s, NIGHTTIME_MINE);
    let record = s.record();
    assert_eq!(odds_at(record, record.main_line_end(), &goal), 0.0);
}

#[test]
fn with_nighttime_mine_in_play_a_non_tera_pokemons_attack_is_unchanged() {
    // Seedot TEF-3, Hang Down {C}{C}.
    const SEEDOT: &str = "TEF-3";
    let mut s = with_attached_and_hand(SEEDOT, &[], &[FIGHTING, FIGHTING], &[NIGHTTIME_MINE]);
    play(&mut s, NIGHTTIME_MINE);
    let record = s.record();
    assert_eq!(
        answer_at(record, record.main_line_end(), &can_attack(SEEDOT, "Hang Down")),
        GoalOdds::AlreadyTrue
    );
}

#[test]
fn air_balloon_lets_a_retreat_cost_2_active_retreat_for_free_to_an_attacker() {
    // Pineco TEF-2 (Retreat Cost 2, no Energy) Active; Riolu SCR-81 (Punch {F}{C}) on the
    // Bench with 2 Fighting from your turns 1 and 2. With Air Balloon on Pineco it retreats for
    // free and Riolu can Punch; without it, Pineco can't retreat.
    const PINECO: &str = "TEF-2";
    const PUNCH_RIOLU: &str = "SCR-81";
    let board = |balloon: bool| {
        let last = if balloon { AIR_BALLOON } else { MAKUHITA };
        let hand = [PINECO, PUNCH_RIOLU, FIGHTING, FIGHTING, last, MAKUHITA, MAKUHITA];
        let deck: Contents = vec![
            (PINECO.into(), 1),
            (PUNCH_RIOLU.into(), 1),
            (FIGHTING.into(), 2),
            (last.into(), if balloon { 1 } else { 0 }),
            (MAKUHITA.into(), if balloon { 55 } else { 56 }),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .collect();
        let mut s = your_turn_1_going_second(deck, &hand, 1, &[MAKUHITA; 6], MAKUHITA);
        let riolu = benched(&s, 0);
        attach(&mut s, FIGHTING, riolu);
        next_turn(&mut s, MAKUHITA);
        attach(&mut s, FIGHTING, riolu);
        if balloon {
            let pineco = active(&s);
            play(&mut s, AIR_BALLOON);
            if let crate::engine::Pause::Choice(_) = s.pause() {
                s.answer(&[crate::engine::Pick::Card(pineco)]).unwrap();
            }
        }
        s
    };
    let goal = can_attack(PUNCH_RIOLU, "Punch");
    let s = board(true);
    let record = s.record();
    assert_eq!(odds_at(record, record.main_line_end(), &goal), 1.0);
    let s = board(false);
    let record = s.record();
    assert_eq!(odds_at(record, record.main_line_end(), &goal), 0.0);
}
