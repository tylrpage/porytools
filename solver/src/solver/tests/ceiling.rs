//! The ceiling (ticket M6 28, `docs/solver.md`, "Ceiling stop"): the chance the goal can
//! still be met at all from a position of the horizon's turn, given where its cards may be.
//! Expected values are worked out by hand: the hypergeometric chance over the cards you
//! haven't seen of how many of the goal's cards are among the 6 face-down prizes.

use super::*;
use crate::engine::{Command, Outcome, Session};
use crate::solver::{Place, ceiling};

const FIRE: &str = "MEE-10"; // Basic Fire Energy

const DECK: [(&str, u32); 4] = [(RIOLU, 4), (MAKUHITA, 4), (POKE_PAD, 4), (FIGHTING, 48)];

fn deck() -> Contents {
    DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect()
}

/// Makuhita Active; in hand Poké Pad (it finds a Riolu or a Makuhita) and 5 Fighting; you drew
/// Fighting. Unseen: 4 Riolu, 3 Makuhita, 3 Poké Pad and 42 Fighting, 52 cards, 6 of them
/// prizes.
const HAND: [&str; 7] = [
    MAKUHITA, POKE_PAD, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
];
const UNSEEN: u32 = 52;

fn at(goal: &Goal) -> f64 {
    let s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    ceiling(cards(), record, record.main_line_end(), goal).unwrap()
}

/// The chance that exactly `x` of `n` unseen copies are prizes.
fn prized(n: u32, x: u32) -> f64 {
    choose(n, x) * choose(UNSEEN - n, 6 - x) / choose(UNSEEN, 6)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn in_hand_ceiling_is_the_chance_enough_copies_are_outside_the_prizes() {
    // At least 1 Riolu: not all 4 prized.
    let one = at(&in_hand(RIOLU, 1));
    assert!(near(one, 1.0 - prized(4, 4)), "{one}");
    // At least 2: at most 2 prized.
    let two = at(&in_hand(RIOLU, 2));
    let expected: f64 = (0..=2).map(|x| prized(4, x)).sum();
    assert!(near(two, expected), "{two}");
    // At least 5: the deck has 4.
    assert_eq!(at(&in_hand(RIOLU, 5)), 0.0);
}

fn in_play(print: &str, at_least: u32, place: Place) -> Goal {
    Goal::InPlay {
        cards: CardGroup {
            names: vec![name(print)],
            prints: Vec::new(),
        },
        at_least,
        place,
    }
}

#[test]
fn in_play_ceiling_counts_copies_already_there_and_the_places_room() {
    // 2 Riolu on the Bench: at most 2 of the 4 prized.
    let two = at(&in_play(RIOLU, 2, Place::Bench));
    let expected: f64 = (0..=2).map(|x| prized(4, x)).sum();
    assert!(near(two, expected), "{two}");
    // 2 Makuhita in play: the Active is one, so 1 of the 3 unseen is enough.
    let makuhita = at(&in_play(MAKUHITA, 2, Place::InPlay));
    assert!(near(makuhita, 1.0 - prized(3, 3)), "{makuhita}");
    // The Active Spot holds 1 Pokémon, the Bench 5.
    assert_eq!(at(&in_play(RIOLU, 2, Place::Active)), 0.0);
    assert_eq!(at(&in_play(FIGHTING, 6, Place::Bench)), 0.0);
}

fn ceiling_of(s: &Session, goal: &Goal) -> f64 {
    let record = s.record();
    ceiling(cards(), record, record.main_line_end(), goal).unwrap()
}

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

#[test]
fn can_attack_and_energy_attached_ceilings_stop_at_the_energy_cap() {
    // No card in the deck attaches Energy: the cap is this turn's attachment.
    let mut s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
    // Makuhita Active: Corkscrew Punch {F} is one attachment away, Confront {F}{F} two.
    assert_eq!(ceiling_of(&s, &can_attack(MAKUHITA, "Corkscrew Punch")), 1.0);
    assert_eq!(ceiling_of(&s, &can_attack(MAKUHITA, "Confront")), 0.0);
    assert_eq!(
        ceiling_of(&s, &energy_attached(MAKUHITA, Some("Fighting"), 1)),
        1.0
    );
    assert_eq!(ceiling_of(&s, &energy_attached(MAKUHITA, None, 2)), 0.0);
    // Riolu's Accelerating Stab {F}: a Riolu outside the prizes.
    let riolu = ceiling_of(&s, &can_attack(RIOLU, "Accelerating Stab"));
    assert!(near(riolu, 1.0 - prized(4, 4)), "{riolu}");
    // With this turn's Energy attached, nothing more can be.
    let card = crate::cards::testing::in_hand(&s, FIGHTING)[0];
    let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
    assert_eq!(ceiling_of(&s, &can_attack(MAKUHITA, "Confront")), 0.0);
    assert_eq!(ceiling_of(&s, &can_attack(RIOLU, "Accelerating Stab")), 0.0);
    assert_eq!(ceiling_of(&s, &energy_attached(MAKUHITA, None, 2)), 0.0);
}

#[test]
fn the_energy_a_pokemon_is_short_of_must_be_outside_the_prizes() {
    // 2 Fighting in the deck, both unseen: Corkscrew Punch needs one of them outside the
    // prizes. Unseen: 4 Riolu, 3 Makuhita, 3 Poké Pad, 2 Fighting, 40 Fire.
    let deck: Contents = [
        (RIOLU, 4),
        (MAKUHITA, 4),
        (POKE_PAD, 4),
        (FIGHTING, 2),
        (FIRE, 46),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [MAKUHITA, POKE_PAD, FIRE, FIRE, FIRE, FIRE, FIRE];
    let s = your_turn_1(deck, &hand, 0, &[FIRE; 6], FIRE);
    let punch = ceiling_of(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert!(near(punch, 1.0 - prized(2, 2)), "{punch}");
    let attached = ceiling_of(&s, &energy_attached(MAKUHITA, Some("Fighting"), 1));
    assert!(near(attached, 1.0 - prized(2, 2)), "{attached}");
    // Any Energy: a Fire will do.
    assert_eq!(ceiling_of(&s, &energy_attached(MAKUHITA, None, 1)), 1.0);
}

/// The chance that exactly `r` of the 4 unseen Riolu and `m` of the 3 unseen Makuhita are
/// prizes.
fn prized_both(r: u32, m: u32) -> f64 {
    choose(4, r) * choose(3, m) * choose(UNSEEN - 7, 6 - r - m) / choose(UNSEEN, 6)
}

#[test]
fn and_and_or_ceilings_are_joint_over_shared_cards() {
    let riolu_or_makuhita = |at_least| Goal::InHand {
        cards: CardGroup {
            names: vec![name(RIOLU), name(MAKUHITA)],
            prints: Vec::new(),
        },
        at_least,
    };
    // 3 Riolu, and 6 of Riolu and Makuhita (the Active Makuhita stays in play: 7 can reach
    // the hand): at most 1 of the 7 prized, which leaves 3 Riolu. Not the product.
    let and = at(&Goal::And {
        parts: vec![in_hand(RIOLU, 3), riolu_or_makuhita(6)],
    });
    let expected = prized_both(0, 0) + prized_both(1, 0) + prized_both(0, 1);
    assert!(near(and, expected), "{and}");
    // 4 Riolu or 3 Makuhita: no Riolu prized, or no Makuhita.
    let or = at(&Goal::Or {
        parts: vec![in_hand(RIOLU, 4), in_hand(MAKUHITA, 3)],
    });
    let none_riolu: f64 = (0..=3).map(|m| prized_both(0, m)).sum();
    let none_makuhita: f64 = (0..=4).map(|r| prized_both(r, 0)).sum();
    let expected = none_riolu + none_makuhita - prized_both(0, 0);
    assert!(near(or, expected), "{or}");
}

#[test]
fn once_the_prizes_are_known_the_ceiling_is_0_or_1() {
    let hand = [
        MAKUHITA, POKE_PAD, POKE_PAD, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let after_search = |prized: &[&str]| {
        let s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
        let mut s = as_you_saw_it(&s, 0);
        let pad = crate::cards::testing::in_hand(&s, POKE_PAD)[0];
        s.submit(Command::PlayCard { card: pad }).unwrap();
        s.call(Outcome::Cards(prints(prized))).unwrap();
        s.answer(&[]).unwrap();
        s
    };
    // A Poké Pad is left to find a Riolu in the deck.
    let two = after_search(&[RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING]);
    assert_eq!(ceiling_of(&two, &in_hand(RIOLU, 1)), 1.0);
    assert_eq!(ceiling_of(&two, &in_hand(RIOLU, 3)), 0.0);
    let all = after_search(&[RIOLU, RIOLU, RIOLU, RIOLU, FIGHTING, FIGHTING]);
    assert_eq!(ceiling_of(&all, &in_hand(RIOLU, 1)), 0.0);
}

/// Going second, by your next turn: Riolu Active; in hand a blank Supporter, Poké Pad and 5
/// Fighting. Your turn 4 opens with Lillie's Determination drawn, 2 unknown cards in the deck
/// and 6 prizes among the 8 unseen: Riolu, 3 Makuhita, 2 Fighting, a blank Supporter and
/// Lillie's Determination.
fn lillie_board() -> Session<'static> {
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
    your_turn_1_going_second(deck, &hand, 0, &prizes, FIGHTING)
}

/// From your view: your turn 4 with Lillie's Determination drawn.
fn lillie_turn_4(s: &Session<'static>) -> Session<'static> {
    let mut line = as_you_saw_it(s, 0);
    next_turn(&mut line, LILLIES_DETERMINATION);
    line
}

/// Then Lillie's Determination shuffles the hand back and draws 8: the blank Supporter, Poké
/// Pad, Makuhita and 5 Fighting. One card is left in the deck.
fn after_lillie(s: &Session<'static>) -> Session<'static> {
    let mut line = lillie_turn_4(s);
    let lillie = crate::cards::testing::in_hand(&line, LILLIES_DETERMINATION)[0];
    line.submit(Command::PlayCard { card: lillie }).unwrap();
    let mut drawn = vec![BLANK_SUPPORTER, POKE_PAD, MAKUHITA];
    drawn.extend([FIGHTING; 5]);
    line.call(Outcome::Cards(prints(&drawn))).unwrap();
    line
}

#[test]
fn after_a_shuffle_back_and_draws_the_ceiling_weighs_the_prize_splits() {
    let s = lillie_board();
    // Turn 4 with Lillie's Determination in hand: 2 Makuhita in hand needs both deck cards to
    // be Makuhita, 3 of the C(8, 2) = 28 pairs alike.
    let turn_4 = lillie_turn_4(&s);
    let two = ceiling_of(&turn_4, &in_hand(MAKUHITA, 2));
    assert!(near(two, 3.0 / 28.0), "{two}");
    // After Lillie's: the 2 unseen cards that were in the deck were Makuhita and the last
    // card c (the drawn Makuhita came from them). Each pair weighs its ways from the unseen
    // cards times the chance c was left of the 9 in the deck (its copies there): Makuhita
    // twice 3 x 2, Makuhita and Riolu 3 x 1, and Fighting 6 x 6, and the blank Supporter
    // 3 x 2, and Lillie's 3 x 1; 54 in all. The second Makuhita needs c Makuhita: 6/54.
    let after = after_lillie(&s);
    let makuhita = ceiling_of(&after, &in_hand(MAKUHITA, 2));
    assert!(near(makuhita, 1.0 / 9.0), "{makuhita}");
    // A Riolu in hand (the other is Active): c Riolu, 3/54.
    let riolu = ceiling_of(&after, &in_hand(RIOLU, 1));
    assert!(near(riolu, 1.0 / 18.0), "{riolu}");
    // Either: 9/54, joint over the same split.
    let either = ceiling_of(
        &after,
        &Goal::Or {
            parts: vec![in_hand(MAKUHITA, 2), in_hand(RIOLU, 1)],
        },
    );
    assert!(near(either, 1.0 / 6.0), "{either}");
}

#[test]
fn after_lillies_shuffles_seen_cards_back_the_ceiling_stop_keeps_the_odds() {
    // By your next turn, 2 Makuhita in hand (the board above, ceiling 3/28 on turn 4).
    // Lillie's Determination first shuffles the hand back and draws 8. Drawing Fighting x5,
    // the blank Supporter, Poké Pad and Makuhita, the last card is Makuhita 1/9 of the time
    // (a brute-force deal of every way the prizes could be, following each card: below,
    // through the engine). M6 01's lower bound forgot which blank Supporter was drawn ("it
    // may have been the known one") and said 2/7, so the plain search rated the line 0.1446,
    // above the ceiling. The ceiling weighs the prizes as the engine's draws do (M6 31), so
    // it is on through the whole line.
    let s = lillie_board();
    let mut line = after_lillie(&s);
    let pad = crate::cards::testing::in_hand(&line, POKE_PAD)[0];
    line.submit(Command::PlayCard { card: pad }).unwrap();
    let crate::engine::Pause::Chance(search) = line.pause() else {
        panic!("{:?}", line.pause());
    };
    let unseen_makuhita = search
        .pool
        .iter()
        .find(|(p, _)| p == MAKUHITA)
        .map_or(0, |(_, n)| *n);
    let in_deck: f64 = search
        .outcomes()
        .into_iter()
        .filter(|(outcome, _)| {
            let Outcome::Cards(prized) = outcome else {
                return false;
            };
            (prized.iter().filter(|p| *p == MAKUHITA).count() as u32) < unseen_makuhita
        })
        .map(|(_, p)| p)
        .sum();
    assert!(near(in_deck, 1.0 / 9.0), "{in_deck}");

    let record = s.record();
    let node = record.main_line_end();
    let goal = in_hand(MAKUHITA, 2);
    let by = |speed_ups| {
        let (answer, _) = odds_with(cards(), record, node, &goal, Horizon::NextTurn, speed_ups).unwrap();
        number(answer)
    };
    let plain = by(SpeedUps::NONE);
    let stopped = by(SpeedUps {
        ceiling: true,
        ..SpeedUps::NONE
    });
    assert!(close(stopped, plain), "{stopped} vs {plain}");
}

#[test]
fn where_nothing_can_go_back_into_the_deck_the_ceiling_stop_saves_positions() {
    // Riolu in hand: Poké Pad finds one whenever one is outside the prizes, which is the
    // ceiling, so the other Poké Pad and the Energy aren't tried after it.
    let hand = [
        MAKUHITA, POKE_PAD, POKE_PAD, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let s = your_turn_1(deck(), &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    let node = record.main_line_end();
    let goal = in_hand(RIOLU, 1);
    let with = |ceiling| {
        let speed_ups = SpeedUps {
            ceiling,
            ..SpeedUps::NONE
        };
        let (answer, stats) = odds_with(cards(), record, node, &goal, Horizon::ThisTurn, speed_ups).unwrap();
        (number(answer), stats.positions)
    };
    let (plain, plain_positions) = with(false);
    let (stopped, stopped_positions) = with(true);
    assert!(close(stopped, plain), "{stopped} vs {plain}");
    assert!(near(plain, 1.0 - prized(4, 4)), "{plain}");
    assert!(
        stopped_positions < plain_positions,
        "{stopped_positions} vs {plain_positions}"
    );
}

#[test]
fn after_run_away_draw_shuffles_dudunsparce_back_the_ceiling_stop_keeps_the_odds() {
    // A Riolu in hand (the board's notes): the ceiling is on from the start, with Dudunsparce
    // in hand, and through the shuffle-back and Poké Pad's weighted first search (M6 31);
    // before, it waited for both. The reference searches with only the transposition table
    // (the plain search takes 5.8M positions here).
    let s = run_away_draw_board();
    let record = s.record();
    let node = record.main_line_end();
    let goal = in_hand(RIOLU, 1);
    let with = |speed_ups| {
        let (answer, stats) = odds_with(cards(), record, node, &goal, Horizon::ThisTurn, speed_ups).unwrap();
        (number(answer), stats.positions)
    };
    let (reference, _) = with(SpeedUps {
        transpositions: true,
        ..SpeedUps::NONE
    });
    let (off, off_positions) = with(SpeedUps {
        ceiling: false,
        ..SpeedUps::ALL
    });
    let (on, on_positions) = with(SpeedUps::ALL);
    assert!(close(off, reference), "{off} vs {reference}");
    assert!(close(on, reference), "{on} with the ceiling stop vs {reference}");
    assert!(reference > 0.0 && reference < 1.0, "{reference}");
    assert!(on_positions < off_positions, "{on_positions} vs {off_positions}");
}

#[test]
fn can_attack_ceiling_counts_an_attacks_own_cost_reduction() {
    // The test-only Discount Test Pokémon with 1 Fighting attached, this turn's attachment
    // used: Discount Tackle {C}{C}{C} "costs {C}{C} less" is paid; Full Tackle {C}{C}{C}
    // can't be.
    let s = with_attached(DISCOUNT_POKEMON, &[], &[FIGHTING]);
    assert_eq!(
        ceiling_of(&s, &can_attack(DISCOUNT_POKEMON, "Discount Tackle")),
        1.0
    );
    assert_eq!(ceiling_of(&s, &can_attack(DISCOUNT_POKEMON, "Full Tackle")), 0.0);
}
