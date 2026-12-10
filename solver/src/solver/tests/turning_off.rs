//! Turning effects off and clearing what stops X (ticket M6b 11, `docs/solver.md`, "Can attack
//! goal (M6b)", "Turning effects off"): replacing a Stadium that raises X's cost, Tool Scrapper
//! on their Genesect so an ACE SPEC way can be played, switching X out and back to end a
//! lockout, and Festival Grounds with Energy on a Paralyzed X. Each way is offered only when
//! what it turns off blocks a piece or an out. Each board is small, with the prizes known
//! (after a Poké Pad that found nothing), and the rules' odds are checked against the reference
//! search's.
//!
//! The cards, from their text: Nighttime Mine: "Attacks used by each Tera Pokémon in play
//! (both yours and your opponent's) cost {C} more."; the test-only Tera Test Pokémon, Tera
//! Tackle {C}{C}; Festival Grounds: "Each Pokémon that has any Energy attached (both yours and
//! your opponent's) recovers from all Special Conditions and can't be affected by any Special
//! Conditions."; Mega Lucario ex (MEG-77) Mega Brave {F}{F}: "During your next turn, this
//! Pokémon can't use Mega Brave." (the rulebook: moving to the Bench ends it), Retreat Cost 2;
//! Riolu (SCR-81) Retreat Cost 1; Riolu (MEG-76) Retreat Cost 2; Makuhita Corkscrew Punch {F};
//! Switch switches your Active with 1 of your Benched Pokémon; Genesect (SFA-40) ACE
//! Nullifier: "If this Pokémon has a Pokémon Tool attached, your opponent can't play any ACE
//! SPEC cards from their hand."; Tool Scrapper: "Choose up to 2 Pokémon Tools attached to
//! Pokémon (yours or your opponent's) and discard them."; the test-only ACE SPEC Switch Test
//! Item, an ACE SPEC Switch.

use super::can_attack::{active, add, attach, best_line, can_attack, checked, decklist, no_way_of};
use super::inert::{SWITCH, contents, play_first};
use super::line_rules::question;
use super::*;
use crate::cards::testing::{
    ACE_SPEC_SWITCH_ITEM, DRAW_2_POKEMON, DRAW_4_SUPPORTER, TERA_POKEMON, in_hand as hand_ids, next_turn,
};
use crate::engine::{Command, Session};
use crate::game::action::{ChangeKind, ConditionKind, Loc, Zone};
use crate::solver::{GoalAnswer, LineStep, NoWay, Piece, SolveError, rules_attempt};

pub(super) const NIGHTTIME_MINE: &str = "ASC-197";
pub(super) const FESTIVAL_GROUNDS: &str = "PRE-108";
const TOOL_SCRAPPER: &str = "ASC-212";
const GENESECT: &str = "SFA-40";
const AIR_BALLOON: &str = "ASC-181";
const PUNCH_RIOLU: &str = "SCR-81";

/// Every card any line of the answer plays, by name.
fn played(s: &Session<'static>, answer: &GoalAnswer) -> Vec<String> {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let mut out = Vec::new();
    let mut stack = vec![&tree.root];
    while let Some(step) = stack.pop() {
        match step {
            LineStep::Command { command, next, .. } => {
                if let Command::PlayCard { card } = command
                    && let Some(c) = s.card(*card)
                {
                    out.push(c.name.clone());
                }
                stack.push(next);
            }
            LineStep::Choice { next, .. } => stack.push(next),
            LineStep::Options { options, .. } => stack.extend(options.iter().map(|o| &*o.line)),
            LineStep::Chance { outcomes, .. } => {
                stack.extend(outcomes.iter().filter_map(|o| o.next.as_deref()));
            }
            LineStep::End { .. } => {}
        }
    }
    out
}

// Replacing the Stadium.

/// Going second: the Tera Test Pokémon Active; on your first turn a Fighting Energy attached
/// and Nighttime Mine played; on your second a second Fighting Energy attached (the attachment
/// used), so Tera Tackle {C}{C} costs {C}{C}{C}: one unit short only because of the Mine.
/// After a Poké Pad that found nothing; in hand `hand` and Hariyama.
fn under_the_mine(hand: &[&'static str]) -> Session<'static> {
    under_the_mine_with(hand, &[])
}

/// As `under_the_mine`, the deck also holding `deck`.
pub(super) fn under_the_mine_with(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut list = vec![
        (TERA_POKEMON, 1),
        (NIGHTTIME_MINE, 1),
        (FIGHTING, 2),
        (POKE_PAD, 1),
    ];
    list.extend_from_slice(deck);
    add(&mut list, hand);
    let mut opening = vec![TERA_POKEMON, NIGHTTIME_MINE, FIGHTING, POKE_PAD];
    opening.extend_from_slice(hand);
    opening.resize(7, HARIYAMA);
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let tera = active(&s);
    attach(&mut s, FIGHTING, tera);
    let mine = hand_ids(&s, NIGHTTIME_MINE)[0];
    s.submit(Command::PlayCard { card: mine }).unwrap();
    next_turn(&mut s, FIGHTING);
    attach(&mut s, FIGHTING, tera);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn another_stadium_replaces_the_mine_and_the_tera_pokemon_attacks() {
    let s = under_the_mine(&[FESTIVAL_GROUNDS]);
    let goal = can_attack(TERA_POKEMON, "Tera Tackle");
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Festival Grounds"]);
}

#[test]
fn with_no_other_stadium_the_energy_piece_has_no_way() {
    let s = under_the_mine(&[]);
    let goal = can_attack(TERA_POKEMON, "Tera Tackle");
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Tera Test Pokémon".into(),
            part: 0,
            piece: Piece::Energy { units: 1 },
        })
    );
}

// Switching X out and back: a lockout on X ends when it moves to the Bench.

/// Going first: Riolu (MEG-76) Active, Riolu (SCR-81) on the Bench. Turn 1 a Fighting Energy
/// onto the Active; turn 2 it evolves into Mega Lucario ex, a second Fighting Energy, and uses
/// Mega Brave. At your turn 3's commands, after a Poké Pad that found nothing: Mega Brave is
/// paid but locked; in hand a Fighting Energy and `hand`.
fn after_mega_brave(hand: &[&'static str]) -> Session<'static> {
    after_mega_brave_with(hand, &[])
}

/// As `after_mega_brave`, the deck also holding `deck`.
fn after_mega_brave_with(hand: &[&'static str], deck: &[(&'static str, u32)]) -> Session<'static> {
    let mut list = vec![
        (RIOLU, 1),
        (PUNCH_RIOLU, 1),
        (MEGA_LUCARIO_EX, 1),
        (FIGHTING, 3),
        (POKE_PAD, 1),
    ];
    list.extend_from_slice(deck);
    add(&mut list, hand);
    let mut opening = vec![RIOLU, PUNCH_RIOLU, FIGHTING, FIGHTING, POKE_PAD];
    opening.extend_from_slice(hand);
    opening.resize(7, HARIYAMA);
    let mut s = your_turn_1(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, MEGA_LUCARIO_EX);
    let card = hand_ids(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: riolu }).unwrap();
    attach(&mut s, FIGHTING, riolu);
    crate::cards::testing::attack(&mut s, 1);
    s.call(crate::engine::Outcome::Cards(prints(&[FIGHTING])))
        .unwrap();
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn a_locked_mega_lucario_switches_out_and_retreats_back() {
    let s = after_mega_brave(&[SWITCH]);
    let (odds, answer) = checked(&s, &can_attack(MEGA_LUCARIO_EX, "Mega Brave"));
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    let at = |word: &str| line.iter().position(|w| w == word);
    // Switch puts Riolu Active (Lucario to the Bench, the lockout over); the Energy onto Riolu
    // pays its retreat back into Lucario.
    let (Some(switch), Some(retreat)) = (at("Switch"), at("retreat")) else {
        panic!("{line:?}");
    };
    assert!(switch < retreat, "{line:?}");
    assert!(
        line.contains(&"attach Basic Fighting Energy".to_string()),
        "{line:?}"
    );
}

#[test]
fn a_locked_mega_lucario_with_no_switch_has_no_line() {
    // Retreating out discards its {F}{F}, and nothing brings it back: 0%, as the reference.
    let s = after_mega_brave(&[]);
    let (odds, _) = checked(&s, &can_attack(MEGA_LUCARIO_EX, "Mega Brave"));
    assert_eq!(odds, 0.0);
}

// A stopped X (Asleep) with nothing in the hand that clears it makes no no-way claim.

/// Going first: Makuhita Active, Riolu (SCR-81, Retreat Cost 1) on the Bench. Turn 1 a Fighting
/// Energy onto Makuhita, so Corkscrew Punch {F} is paid; at your turn 2's commands Makuhita is
/// Asleep, after a Poké Pad that found nothing; in hand a Fighting Energy and `hand`.
fn asleep_makuhita(hand: &[&'static str]) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 1), (PUNCH_RIOLU, 1), (FIGHTING, 3), (POKE_PAD, 1)];
    add(&mut list, hand);
    let mut opening = vec![MAKUHITA, PUNCH_RIOLU, FIGHTING, POKE_PAD];
    opening.extend_from_slice(hand);
    opening.resize(7, HARIYAMA);
    let mut s = your_turn_1(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let makuhita = active(&s);
    attach(&mut s, FIGHTING, makuhita);
    next_turn(&mut s, FIGHTING);
    let mut s = with_conditions(&s, makuhita, &[ConditionKind::Asleep]);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn an_asleep_x_with_nothing_to_clear_it_makes_no_no_way_claim() {
    // Riolu's retreat can't be paid for Makuhita's sake (Makuhita's own retreat takes its
    // Energy), and nothing switches: the reference is 0%, and the rules stay not answered yet
    // (no claim of no way).
    let s = asleep_makuhita(&[]);
    let goal = can_attack(MAKUHITA, "Corkscrew Punch");
    let record = s.record();
    assert_eq!(odds_at(record, record.main_line_end(), &goal), 0.0);
    let attempt = rules_attempt(&question(record, &goal), u64::MAX);
    assert!(matches!(attempt, Err(SolveError::NotAnsweredYet)), "{attempt:?}");
}

#[test]
fn an_asleep_x_with_a_switching_card_in_the_hand_switches_out_and_back() {
    // Switch puts Riolu Active (Makuhita, on the Bench, wakes up); the Energy onto Riolu pays
    // its retreat back into Makuhita, whose {F} stays.
    let s = asleep_makuhita(&[SWITCH]);
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    let at = |word: &str| line.iter().position(|w| w == word);
    let (Some(switch), Some(retreat)) = (at("Switch"), at("retreat")) else {
        panic!("{line:?}");
    };
    assert!(switch < retreat, "{line:?}");
}

// Festival Grounds with Energy on X.

/// Going second: Makuhita Active, Paralyzed, nothing attached; after a Poké Pad that found
/// nothing, `hand` in hand.
fn paralyzed_makuhita(hand: &[&'static str]) -> Session<'static> {
    let mut list = vec![(MAKUHITA, 1), (POKE_PAD, 1)];
    add(&mut list, hand);
    let mut opening = vec![MAKUHITA, POKE_PAD];
    opening.extend_from_slice(hand);
    opening.resize(7, HARIYAMA);
    let s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let mut s = with_conditions(&s, active(&s), &[ConditionKind::Paralyzed]);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn a_paralyzed_x_with_festival_grounds_and_an_energy_is_reached() {
    let s = paralyzed_makuhita(&[FESTIVAL_GROUNDS, FIGHTING]);
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert!(line.contains(&"Festival Grounds".to_string()), "{line:?}");
    assert!(
        line.contains(&"attach Basic Fighting Energy".to_string()),
        "{line:?}"
    );
}

#[test]
fn festival_grounds_already_in_play_the_attachment_cures_x() {
    let mut s = paralyzed_makuhita(&[FESTIVAL_GROUNDS, FIGHTING]);
    let card = hand_ids(&s, FESTIVAL_GROUNDS)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["attach Basic Fighting Energy"]);
}

#[test]
fn a_paralyzed_x_with_only_an_energy_has_no_line() {
    let s = paralyzed_makuhita(&[FIGHTING]);
    let goal = can_attack(MAKUHITA, "Corkscrew Punch");
    let record = s.record();
    assert_eq!(odds_at(record, record.main_line_end(), &goal), 0.0);
}

#[test]
fn a_paralyzed_riolu_evolving_into_x_recovers() {
    // Riolu (MEG-76) Active and Paralyzed with {F}{F}; Mega Lucario ex in hand: evolving
    // clears the Special Condition (the In play piece's evolve way).
    let list = [(RIOLU, 1), (MEGA_LUCARIO_EX, 1), (FIGHTING, 3), (POKE_PAD, 1)];
    let opening = [RIOLU, FIGHTING, FIGHTING, POKE_PAD, HARIYAMA, HARIYAMA, HARIYAMA];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, MEGA_LUCARIO_EX);
    attach(&mut s, FIGHTING, riolu);
    let mut s = with_conditions(&s, riolu, &[ConditionKind::Paralyzed]);
    play_first(&mut s, POKE_PAD);
    let (odds, answer) = checked(&s, &can_attack(MEGA_LUCARIO_EX, "Mega Brave"));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["evolve into Mega Lucario ex"]);
}

// Tool Scrapper on their Genesect.

/// Going second against a known deck: your Riolu (MEG-76, Retreat Cost 2, nothing attached)
/// Active and Makuhita on the Bench; their `their_active` Active with Air Balloon attached.
/// After a Poké Pad that found nothing, in hand: a Fighting Energy, Tool Scrapper, `switch` and
/// Hariyama. Makuhita needs the Active Spot and {F}; the retreat can't be paid.
fn facing_a_tool(their_active: &'static str, switch: &'static str) -> Session<'static> {
    let opening = [
        RIOLU,
        MAKUHITA,
        FIGHTING,
        POKE_PAD,
        TOOL_SCRAPPER,
        switch,
        HARIYAMA,
    ];
    let mut list = Vec::new();
    add(&mut list, &opening);
    let mut theirs = vec![their_active, AIR_BALLOON];
    theirs.resize(7, MAKUHITA);
    let mut their_list = Vec::new();
    add(&mut their_list, &theirs);
    their_list.push((MAKUHITA, 60 - theirs.len() as u32));
    let s = crate::cards::testing::against(
        1,
        crate::cards::testing::Side {
            deck: decklist(&list),
            hand: &opening,
            bench: 1,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
        crate::cards::testing::Side {
            deck: contents(&their_list),
            hand: &theirs,
            bench: 0,
            prizes: &[MAKUHITA; 6],
            draw: MAKUHITA,
        },
    );
    let them = &s.state().players[1];
    let balloon = them
        .hand
        .iter()
        .copied()
        .find(|&id| s.state().print_of(id) == Some(AIR_BALLOON))
        .unwrap();
    let on = them.active.as_ref().unwrap().stack[0];
    let mut s = with_changes(
        &s,
        vec![ChangeKind::Move {
            cards: vec![balloon],
            to: Loc {
                zone: Zone::Attached { on },
                player: None,
            },
        }],
    );
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn tool_scrapper_on_their_genesect_lets_the_ace_spec_switch_be_played() {
    let s = facing_a_tool(GENESECT, ACE_SPEC_SWITCH_ITEM);
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    let at = |word: &str| line.iter().position(|w| w == word);
    let (Some(scrapper), Some(switch)) = (at("Tool Scrapper"), at("ACE SPEC Switch Test Item")) else {
        panic!("{line:?}");
    };
    assert!(scrapper < switch, "{line:?}");
}

#[test]
fn tool_scrapper_is_not_proposed_when_the_tool_blocks_nothing() {
    // Their Genesect's Tool blocks only ACE SPEC cards, and Switch isn't one.
    let s = facing_a_tool(GENESECT, SWITCH);
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert_eq!(odds, 1.0);
    assert!(!played(&s, &answer).contains(&"Tool Scrapper".to_string()));
    // On their Makuhita the Tool blocks nothing either, not even the ACE SPEC Switch.
    let s = facing_a_tool(MAKUHITA, ACE_SPEC_SWITCH_ITEM);
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert_eq!(odds, 1.0);
    assert!(!played(&s, &answer).contains(&"Tool Scrapper".to_string()));
}

// Draws: the groups keep apart the cards of the ways that turn effects off.

#[test]
fn a_locked_mega_lucario_draws_for_switch_and_matches_the_reference() {
    // The Draw 4 Supporter shuffles away the Energy that pays Riolu's retreat back: Switch and
    // a Fighting Energy are both needed from the draw.
    let s = after_mega_brave_with(&[DRAW_4_SUPPORTER], &[(SWITCH, 2)]);
    let (odds, _) = checked(&s, &can_attack(MEGA_LUCARIO_EX, "Mega Brave"));
    assert!(odds > 0.0 && odds < 1.0, "{odds}");
}

#[test]
fn under_the_mine_the_draw_looks_for_another_stadium_and_matches_the_reference() {
    let s = under_the_mine_with(&[DRAW_4_SUPPORTER], &[(FESTIVAL_GROUNDS, 2)]);
    let (odds, _) = checked(&s, &can_attack(TERA_POKEMON, "Tera Tackle"));
    assert!(odds > 0.0 && odds < 1.0, "{odds}");
}

// An Ability removed while its holder is Active: switched out first.

const FLUTTER_MANE: &str = "PRE-43";

#[test]
fn under_flutter_mane_switch_frees_the_draw_ability_and_matches_the_reference() {
    // Their Flutter Mane removes the Abilities of your Active, the test-only Draw 2 Pokémon
    // ("Once during your turn, you may draw 2 cards."). Makuhita on the Bench needs the Active
    // Spot and {F}, which only a draw finds: Switch Makuhita in, then Draw 2 from the Bench.
    let opening = [
        DRAW_2_POKEMON,
        MAKUHITA,
        SWITCH,
        POKE_PAD,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut list = vec![(FIGHTING, 4)];
    add(&mut list, &opening[..4]);
    let mut theirs = vec![FLUTTER_MANE];
    theirs.resize(7, MAKUHITA);
    let their_list = vec![(FLUTTER_MANE, 1), (MAKUHITA, 59)];
    let mut s = crate::cards::testing::against(
        0,
        crate::cards::testing::Side {
            deck: decklist(&list),
            hand: &opening,
            bench: 1,
            prizes: &[HARIYAMA; 6],
            draw: HARIYAMA,
        },
        crate::cards::testing::Side {
            deck: contents(&their_list),
            hand: &theirs,
            bench: 0,
            prizes: &[MAKUHITA; 6],
            draw: MAKUHITA,
        },
    );
    play_first(&mut s, POKE_PAD);
    let (odds, answer) = checked(&s, &can_attack(MAKUHITA, "Corkscrew Punch"));
    assert!(odds > 0.0 && odds < 1.0, "{odds}");
    assert_eq!(best_line(&s, &answer)[0], "Switch");
}
