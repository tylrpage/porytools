//! Several wanted Pokémon: Energy pieces (ticket M6b 34, `docs/solver.md`, "Several board parts
//! in one `and`", "Shared limits"): an `and` whose wanted Pokémon ask for Energy on two
//! different Pokémon. The turn's attachment is an option per wanted Pokémon short of Energy,
//! beside the Active's retreat, and so is what an accelerator attaches to; pruning counts the
//! wanted Pokémon together. Each board is small, with the prizes known (after a Poké Pad that
//! found nothing), and the rules' odds are checked against the reference search's; each prints
//! its positions.
//!
//! The cards, from their text: Riolu (MEG-76), Makuhita (MEG-72) and Solrock (MEG-75) are Basic
//! Fighting Pokémon; Riolu's and Makuhita's Retreat Cost is 2; Makuhita's Corkscrew Punch costs
//! {F}; Mega Lucario ex (MEG-77) evolves from Riolu. Switch switches your Active with 1 of your
//! Benched Pokémon. The test-only Energy Attach Item: "Attach a Basic Fighting Energy card from
//! your discard pile to 1 of your Benched Fighting Pokémon." The test-only Draw 4 Supporter:
//! "Shuffle your hand into your deck. Then, draw 4 cards." Basic Energy provides its one type;
//! an Energy attached part with no type counts Energy cards. A Pokémon put into play this turn
//! can't evolve (the engine's timing rule).

use super::can_attack::{
    active, add, attach, benched, best_line, can_attack, competing_of, decklist, no_way_of, outs_of,
};
use super::draws_on_pieces::{c, deck_size};
use super::in_play_piece::in_play;
use super::inert::{PSYCHIC, SOLROCK, SWITCH, play_first};
use super::line_rules::question;
use super::*;
use crate::cards::testing::{DRAW_4_SUPPORTER, ENERGY_ATTACH_ITEM, in_hand, with_in_discard};
use crate::engine::{Command, Session};
use crate::game::Id;
use crate::solver::{Attempt, GoalAnswer, LineStep, NoWay, Piece, Place, rules_attempt};

fn and(parts: Vec<Goal>) -> Goal {
    Goal::And { parts }
}

fn energy_on(pokemon: &str, energy: Option<&str>, at_least: u32) -> Goal {
    Goal::EnergyAttached {
        pokemon: name(pokemon),
        energy: energy.map(Into::into),
        at_least,
    }
}

/// The rules' answer and positions, after checking its odds equal the reference search's.
fn checked(s: &Session<'static>, goal: &Goal, board: &str) -> (f64, GoalAnswer, u64) {
    let record = s.record().clone();
    let (answer, positions) = match rules_attempt(&question(&record, goal), u64::MAX).unwrap() {
        Attempt::Answer { answer, positions } => (answer, positions),
        other => panic!("{board}: {other:?}"),
    };
    let GoalAnswer::Odds { odds, .. } = &answer else {
        panic!("{board}: already true");
    };
    let reference = odds_at(&record, record.main_line_end(), goal);
    assert!(
        close(*odds, reference),
        "{board}: {odds} by the rules vs {reference}"
    );
    eprintln!("{board}: {odds} in {positions} positions");
    (*odds, answer, positions)
}

fn root(answer: &GoalAnswer) -> &LineStep {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    &tree.root
}

/// Where the best line's first play attaches the turn's Energy (the best option's, when the
/// root holds options).
fn first_attach(answer: &GoalAnswer) -> Option<Id> {
    let step = match root(answer) {
        LineStep::Options { options, .. } => options
            .iter()
            .max_by(|a, b| a.line.odds().total_cmp(&b.line.odds()))
            .map(|o| &*o.line)?,
        step => step,
    };
    match step {
        LineStep::Command {
            command: Command::AttachEnergy { onto, .. },
            ..
        } => Some(*onto),
        _ => None,
    }
}

/// Going second, your turn 2 or later, the prizes known (a Poké Pad that found nothing):
/// `active` Active and `bench` on the Bench, each of `attached` (an Energy, and 0 for the
/// Active or 1 + the Bench index) attached on a turn of its own, the attachment unused. In
/// hand: `hand` and Hariyama; then `discard` (cards of the hand) put into the discard pile.
/// The deck also holds `deck`.
fn team(
    active_print: &'static str,
    bench: &[&'static str],
    attached: &[(&'static str, usize)],
    hand: &[&'static str],
    discard: &[&'static str],
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut opening = vec![active_print];
    opening.extend_from_slice(bench);
    opening.push(POKE_PAD);
    if let Some((energy, _)) = attached.first() {
        opening.push(energy);
    }
    assert!(opening.len() <= 7, "{opening:?}");
    while opening.len() < 7 {
        opening.push(HARIYAMA);
    }
    let mut list = deck.to_vec();
    add(&mut list, &opening);
    for (energy, _) in attached.iter().skip(1) {
        add(&mut list, &[energy]);
    }
    add(&mut list, hand);
    list.retain(|(p, _)| *p != HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, bench.len(), &[HARIYAMA; 6], HARIYAMA);
    for (n, (energy, at)) in attached.iter().enumerate() {
        if n > 0 {
            next_turn(&mut s, energy);
        }
        let onto = if *at == 0 { active(&s) } else { benched(&s, at - 1) };
        attach(&mut s, energy, onto);
    }
    for &print in hand {
        next_turn(&mut s, print);
    }
    if hand.is_empty() {
        next_turn(&mut s, HARIYAMA);
    }
    play_first(&mut s, POKE_PAD);
    let mut gone: Vec<Id> = Vec::new();
    for print in discard {
        let card = in_hand(&s, print)
            .into_iter()
            .find(|c| !gone.contains(c))
            .unwrap();
        gone.push(card);
    }
    if gone.is_empty() {
        s
    } else {
        with_in_discard(&s, &gone)
    }
}

/// At least 1 Fighting on Riolu and on Makuhita: Riolu named first, so the first wanted
/// Pokémon isn't always the one to attach to.
fn riolu_and_makuhita() -> Goal {
    and(vec![
        energy_on(RIOLU, Some("Fighting"), 1),
        energy_on(MAKUHITA, Some("Fighting"), 1),
    ])
}

/// Makuhita Active, Riolu on the Bench, nothing attached; a Fighting in the hand and one in the
/// discard pile, the Draw 4 Supporter; `items` Energy Attach Items in the deck.
fn each_short_1(items: u32) -> Session<'static> {
    let mut deck = vec![(ENERGY_ATTACH_ITEM, items)];
    deck.retain(|(_, n)| *n > 0);
    team(
        MAKUHITA,
        &[RIOLU],
        &[],
        &[FIGHTING, FIGHTING, DRAW_4_SUPPORTER],
        &[FIGHTING],
        &deck,
    )
}

/// The Draw 4 Supporter's chance of at least 1 of `k` cards, the hand of `s` less the
/// Supporter and `played` cards shuffled back.
fn draws_one_of(s: &Session, k: u32, played: u32) -> f64 {
    let n = deck_size(s) + s.state().players[0].hand.len() as u32 - 1 - played;
    1.0 - c(n - k, 4) / c(n, 4)
}

#[test]
fn x_and_y_each_short_1_attach_onto_the_one_the_accelerator_cant_reach() {
    // The Item attaches to a Benched Pokémon only: the attachment goes onto Makuhita (Active),
    // then the Supporter draws for the Item, which puts the discarded Fighting onto Riolu.
    let s = each_short_1(2);
    let (odds, answer, _) = checked(&s, &riolu_and_makuhita(), "each short 1, the Item in the deck");
    assert!(close(odds, draws_one_of(&s, 2, 1)), "{odds}");
    assert_eq!(first_attach(&answer), Some(active(&s)));
}

#[test]
fn x_and_y_each_short_1_with_nothing_accelerating_is_0_at_once() {
    let s = each_short_1(0);
    let (odds, answer, positions) = checked(&s, &riolu_and_makuhita(), "each short 1, nothing accelerating");
    assert_eq!(odds, 0.0);
    assert!(
        matches!(root(&answer), LineStep::End { reached: false }),
        "{:?}",
        root(&answer)
    );
    assert!(positions <= 1, "{positions}");
    // No piece has no way alone: the two that compete are named, in the goal's order.
    assert_eq!(no_way_of(&answer), None);
    assert_eq!(
        competing_of(&answer),
        [
            NoWay {
                name: "Riolu".into(),
                part: 0,
                piece: Piece::Energy { units: 1 },
            },
            NoWay {
                name: "Makuhita".into(),
                part: 1,
                piece: Piece::Energy { units: 1 },
            },
        ]
    );
    // The Fighting Energy is still listed with the outs: it is what each piece alone would use.
    let outs = outs_of(&answer);
    assert!(outs.iter().any(|(print, _, _)| print == FIGHTING), "{outs:?}");
    for part in [
        energy_on(RIOLU, Some("Fighting"), 1),
        energy_on(MAKUHITA, Some("Fighting"), 1),
    ] {
        assert_eq!(checked(&s, &part, "one of the two").0, 1.0);
    }
}

#[test]
fn x_and_y_each_short_1_with_an_accelerator_out_of_reach_names_nothing() {
    // The Energy Attach Item is in the deck and nothing draws it: 0%, but the deck still holds
    // a way, so no piece is named.
    let s = team(
        MAKUHITA,
        &[RIOLU],
        &[],
        &[FIGHTING, FIGHTING],
        &[FIGHTING],
        &[(ENERGY_ATTACH_ITEM, 1)],
    );
    let (odds, answer, _) = checked(&s, &riolu_and_makuhita(), "each short 1, the Item out of reach");
    assert_eq!(odds, 0.0);
    assert_eq!(no_way_of(&answer), None);
    assert_eq!(competing_of(&answer), []);
}

#[test]
fn an_accelerators_energy_is_an_option_per_wanted_pokemon() {
    // Solrock Active, Riolu and Makuhita on the Bench; the Energy Attach Item and a Psychic in
    // the hand, a Fighting in the discard pile. The Item's Fighting can go onto either: onto
    // Makuhita, the Psychic then goes onto Riolu (any Energy); onto Riolu, nothing fills
    // Makuhita's Fighting.
    let s = team(
        SOLROCK,
        &[RIOLU, MAKUHITA],
        &[],
        &[ENERGY_ATTACH_ITEM, PSYCHIC, FIGHTING],
        &[FIGHTING],
        &[],
    );
    let goal = and(vec![
        energy_on(RIOLU, None, 1),
        energy_on(MAKUHITA, Some("Fighting"), 1),
    ]);
    let (odds, answer, _) = checked(&s, &goal, "the Item's Energy onto either");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert!(line.contains(&"Energy Attach Item".to_string()), "{line:?}");
    assert!(
        line.contains(&"attach Basic Psychic Energy".to_string()),
        "{line:?}"
    );
}

/// Riolu Active with a Psychic (one more Energy to retreat), Makuhita on the Bench with a
/// Fighting (Corkscrew Punch paid), Solrock on the Bench with nothing; a Fighting and `hand` in
/// the hand, the deck also holding `deck`.
fn retreat_and_solrock(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut all = vec![FIGHTING];
    all.extend_from_slice(hand);
    team(
        RIOLU,
        &[MAKUHITA, SOLROCK],
        &[(PSYCHIC, 0), (FIGHTING, 1)],
        &all,
        &[],
        deck,
    )
}

fn punch_and_solrock() -> Goal {
    and(vec![
        can_attack(MAKUHITA, "Corkscrew Punch"),
        energy_on(SOLROCK, Some("Fighting"), 1),
    ])
}

#[test]
fn can_attack_needing_the_retreats_energy_and_y_short_1() {
    // Nothing else: the one attachment pays the retreat or fills Solrock, not both.
    let s = retreat_and_solrock(&[], &[]);
    let (odds, answer, _) = checked(&s, &punch_and_solrock(), "the retreat and Solrock");
    assert_eq!(odds, 0.0);
    assert!(
        matches!(root(&answer), LineStep::End { reached: false }),
        "{:?}",
        root(&answer)
    );
    // The retreat's way gets Makuhita Active alone, and Solrock has its way alone.
    assert_eq!(no_way_of(&answer), None);
    assert_eq!(
        competing_of(&answer),
        [
            NoWay {
                name: "Makuhita".into(),
                part: 0,
                piece: Piece::Active,
            },
            NoWay {
                name: "Solrock".into(),
                part: 1,
                piece: Piece::Energy { units: 1 },
            },
        ]
    );
    // Switch in the hand: Switch, the attachment onto Solrock.
    let s = retreat_and_solrock(&[SWITCH], &[]);
    let (odds, answer, _) = checked(&s, &punch_and_solrock(), "the retreat and Solrock, Switch");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    for play in ["Switch", "attach Basic Fighting Energy"] {
        assert!(line.contains(&play.to_string()), "{play} not in {line:?}");
    }
    // Switch in the deck and the Draw 4 Supporter: the attachment onto Solrock (not onto Riolu
    // for the retreat), then the Supporter draws for Switch.
    let s = retreat_and_solrock(&[DRAW_4_SUPPORTER], &[(SWITCH, 2)]);
    let (odds, answer, _) = checked(&s, &punch_and_solrock(), "the retreat and Solrock, the Supporter");
    assert!(close(odds, draws_one_of(&s, 2, 1)), "{odds}");
    assert_eq!(first_attach(&answer), Some(benched(&s, 1)));
}

#[test]
fn two_energy_cards_and_a_draw_supporter() {
    // Makuhita Active wants a Fighting, Riolu on the Bench any Energy; a Fighting and a Psychic
    // in the hand, a Fighting in the discard pile, 2 Energy Attach Items in the deck. The
    // Fighting onto Makuhita, then the Supporter draws for the Item (onto Riolu); the Psychic
    // onto Riolu leaves Makuhita to the Item, which can't reach the Active.
    let goal = and(vec![
        energy_on(RIOLU, None, 1),
        energy_on(MAKUHITA, Some("Fighting"), 1),
    ]);
    let s = team(
        MAKUHITA,
        &[RIOLU],
        &[],
        &[FIGHTING, PSYCHIC, FIGHTING, DRAW_4_SUPPORTER],
        &[FIGHTING],
        &[(ENERGY_ATTACH_ITEM, 2)],
    );
    let (odds, _, _) = checked(&s, &goal, "two Energy cards, the Supporter");
    assert!(close(odds, draws_one_of(&s, 2, 1)), "{odds}");
    // The Energy in the deck: the Supporter draws for a Fighting and the Item.
    let s = team(
        MAKUHITA,
        &[RIOLU],
        &[],
        &[FIGHTING, DRAW_4_SUPPORTER],
        &[FIGHTING],
        &[(ENERGY_ATTACH_ITEM, 2), (FIGHTING, 3), (PSYCHIC, 3)],
    );
    checked(&s, &goal, "the Energy in the deck, the Supporter");
}

/// Solrock Active, a Riolu benched last turn with a Fighting attached; Mega Lucario ex, a
/// second Riolu and a Fighting in the hand.
fn riolu_holding_the_energy() -> Session<'static> {
    team(
        SOLROCK,
        &[RIOLU],
        &[(FIGHTING, 1)],
        &[MEGA_LUCARIO_EX, RIOLU, FIGHTING],
        &[],
        &[],
    )
}

#[test]
fn evolving_the_riolu_holding_the_energy_is_an_option() {
    // Evolving the old Riolu takes away the Fighting "on Riolu" counts: the new Riolu (which
    // can't evolve this turn) is benched and gets the attachment.
    let s = riolu_holding_the_energy();
    let goal = and(vec![
        energy_on(RIOLU, Some("Fighting"), 1),
        in_play(MEGA_LUCARIO_EX, Place::InPlay),
    ]);
    let (odds, answer, _) = checked(&s, &goal, "the Riolu holding the Energy, Mega Lucario ex in play");
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    for play in [
        "evolve into Mega Lucario ex",
        "bench Riolu",
        "attach Basic Fighting Energy",
    ] {
        assert!(line.contains(&play.to_string()), "{play} not in {line:?}");
    }
    // Both asking for Energy: the Fighting stays on Mega Lucario ex.
    let goal = and(vec![
        energy_on(RIOLU, Some("Fighting"), 1),
        energy_on(MEGA_LUCARIO_EX, Some("Fighting"), 1),
    ]);
    let (odds, _, _) = checked(
        &s,
        &goal,
        "the Riolu holding the Energy, Energy on Mega Lucario ex",
    );
    assert_eq!(odds, 1.0);
}
