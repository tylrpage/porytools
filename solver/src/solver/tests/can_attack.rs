//! The Can attack line rules with no draw (ticket M6b 08, `docs/solver.md`, "Can attack goal
//! (M6b)"): the pieces (Active, Energy), their ways and the turn's shared limits, pruning,
//! the outs from the ways left, and 0% at once naming a piece with no way. Each board is
//! small, with the prizes known (after a Poké Pad that found nothing), and the rules' odds are
//! checked against the reference search's.
//!
//! The cards, from their text: Riolu (MEG-76) Accelerating Stab {F}, Retreat Cost 2; Mega
//! Lucario ex (MEG-77) evolves from Riolu, Mega Brave {F}{F}; Riolu (SCR-81) Punch {F}{C};
//! Switch switches your Active with 1 of your Benched Pokémon; Kieran's first mode is the
//! switch; Meowth ex, benched from the hand, may search your deck for a Supporter; the
//! test-only Energy Attach Item attaches a Basic Fighting Energy from your discard pile to 1 of
//! your Benched Fighting Pokémon; Enriching Energy provides {C} and draws 4 when attached from
//! the hand. Hariyama (a Stage 1 with no Makuhita in play) can't be played.

use super::inert::{MEOWTH_EX, PSYCHIC, SOLROCK, SWITCH, contents, play_first};
use super::line_rules::answer;
use super::*;
use crate::engine::{Command, Pick, Session};
use crate::game::Id;
use crate::solver::{GoalAnswer, LineStep, NoWay, OptionPlay, OptionTarget, OutKind, OutPlace, Piece, Slot};

const KIERAN: &str = "PRE-113";
const ENERGY_ATTACH_ITEM: &str = "TEST-17";
const ENRICHING: &str = "SSP-191";
const PUNCH_RIOLU: &str = "SCR-81";

pub(super) fn can_attack(pokemon: &str, attack: &str) -> Goal {
    Goal::CanAttack {
        pokemon: name(pokemon),
        attack: attack.into(),
    }
}

fn mega_brave() -> Goal {
    can_attack(MEGA_LUCARIO_EX, "Mega Brave")
}

/// The decklist: `list`, filled to 60 with Hariyama.
pub(super) fn decklist(list: &[(&str, u32)]) -> Contents {
    let mut deck = contents(list);
    let used: u32 = deck.iter().map(|(_, n)| n).sum();
    deck.push((HARIYAMA.into(), 60 - used));
    deck
}

/// Adds one copy of each print to the list.
pub(super) fn add(list: &mut Vec<(&'static str, u32)>, prints: &[&'static str]) {
    for &p in prints {
        match list.iter_mut().find(|(q, _)| *q == p) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
}

pub(super) fn active(s: &Session) -> Id {
    s.state().players[0].active.as_ref().unwrap().stack[0]
}

pub(super) fn benched(s: &Session, i: usize) -> Id {
    s.state().players[0].bench[i].stack[0]
}

pub(super) fn attach(s: &mut Session, print: &str, onto: Id) {
    let card = crate::cards::testing::in_hand(s, print)[0];
    s.submit(Command::AttachEnergy { card, onto }).unwrap();
}

/// Going second: Riolu Active with a Psychic Energy (Retreat Cost 2: one more needed), Mega
/// Lucario ex on the Bench with `on_lucario` Fighting Energy (Mega Brave {F}{F}), at your
/// commands after a Poké Pad that found nothing (the prizes known), this turn's attachment
/// unused. In hand: a Fighting Energy, `hand` and Hariyama; the deck also holds `deck`.
pub(super) fn lucario(
    on_lucario: u32,
    hand: &[&'static str],
    deck: &[(&'static str, u32)],
) -> Session<'static> {
    let mut s = lucario_before_a_search(on_lucario, hand, deck, &[HARIYAMA; 6]);
    play_first(&mut s, POKE_PAD);
    s
}

/// `lucario`'s board before any deck search: the Poké Pad still in hand, the prizes
/// (`prizes`) unknown to the player.
fn lucario_before_a_search(
    on_lucario: u32,
    hand: &[&'static str],
    deck: &[(&'static str, u32)],
    prizes: &[&str],
) -> Session<'static> {
    let mut list = deck.to_vec();
    add(
        &mut list,
        &[
            RIOLU,
            RIOLU,
            PSYCHIC,
            POKE_PAD,
            FIGHTING,
            MEGA_LUCARIO_EX,
            FIGHTING,
        ],
    );
    for _ in 1..on_lucario {
        add(&mut list, &[FIGHTING]);
    }
    add(&mut list, hand);
    let opening = [RIOLU, RIOLU, PSYCHIC, POKE_PAD, FIGHTING, HARIYAMA, HARIYAMA];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, prizes, HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, PSYCHIC, riolu);
    next_turn(&mut s, MEGA_LUCARIO_EX);
    let bench = benched(&s, 0);
    let card = crate::cards::testing::in_hand(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: bench }).unwrap();
    attach(&mut s, FIGHTING, bench);
    for _ in 1..on_lucario {
        next_turn(&mut s, FIGHTING);
        attach(&mut s, FIGHTING, bench);
    }
    for &print in hand {
        next_turn(&mut s, print);
    }
    next_turn(&mut s, FIGHTING);
    s
}

/// The rules' answer, after checking its odds equal the reference search's (never above).
pub(super) fn checked(s: &Session<'static>, goal: &Goal) -> (f64, GoalAnswer) {
    let answer = answer(s, goal);
    let GoalAnswer::Odds { odds, .. } = &answer else {
        panic!("already true");
    };
    let record = s.record();
    let reference = odds_at(record, record.main_line_end(), goal);
    assert!(close(*odds, reference), "{odds} by the rules vs {reference}");
    (*odds, answer)
}

pub(super) fn outs_of(answer: &GoalAnswer) -> Vec<(String, OutPlace, OutKind)> {
    let GoalAnswer::Odds { outs, .. } = answer else {
        panic!("already true");
    };
    outs.outs
        .iter()
        .map(|o| (o.print.clone(), o.place, o.kind))
        .collect()
}

/// The one piece a 0% answer names as having no way by itself.
pub(super) fn no_way_of(answer: &GoalAnswer) -> Option<NoWay> {
    let GoalAnswer::Odds { no_way, .. } = answer else {
        panic!("already true");
    };
    match no_way.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// The pieces a 0% answer names as competing: each has a way alone, together none.
pub(super) fn competing_of(answer: &GoalAnswer) -> Vec<NoWay> {
    let GoalAnswer::Odds { no_way, .. } = answer else {
        panic!("already true");
    };
    if no_way.len() > 1 {
        no_way.clone()
    } else {
        Vec::new()
    }
}

/// The commands and choices of the best line, in words: each command's card ("Switch",
/// "attach Basic Fighting Energy", "retreat"), and each choice's picks.
pub(super) fn best_line(s: &Session<'static>, answer: &GoalAnswer) -> Vec<String> {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let mut at = s.clone();
    let mut out = Vec::new();
    let mut step = &tree.root;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                let name = |id: Id| at.card(id).unwrap().name.clone();
                out.push(match command {
                    Command::PlayCard { card } => name(*card),
                    Command::PlayBasic { card } => format!("bench {}", name(*card)),
                    Command::AttachEnergy { card, .. } => format!("attach {}", name(*card)),
                    Command::Retreat { .. } => "retreat".into(),
                    Command::Evolve { card, .. } => format!("evolve into {}", name(*card)),
                    other => format!("{other:?}"),
                });
                at.submit(command.clone()).unwrap();
                step = next;
            }
            LineStep::Choice { picks, next, .. } => {
                let words: Vec<String> = picks
                    .iter()
                    .map(|p| match p {
                        Pick::Print(print) => cards().of_print(print).unwrap().name.clone(),
                        Pick::Card(id) => {
                            let me = &at.state().players[0];
                            let top = me
                                .active
                                .iter()
                                .chain(&me.bench)
                                .find(|pk| pk.stack[0] == *id)
                                .map_or(*id, |pk| *pk.stack.last().unwrap());
                            at.card(top).unwrap().name.clone()
                        }
                        Pick::Count(i) => format!("mode {i}"),
                        other => format!("{other:?}"),
                    })
                    .collect();
                out.push(format!("({})", words.join(", ")));
                at.answer(picks).unwrap();
                step = next;
            }
            LineStep::Options { options, .. } => step = &options[0].line,
            LineStep::Chance { .. } => {
                out.push("draw".into());
                break;
            }
            LineStep::End { reached } => {
                assert!(*reached || out.is_empty(), "{out:?} doesn't reach");
                break;
            }
        }
    }
    out
}

// The owner's example: Mega Lucario ex on the Bench short one Fighting, the Active needing one
// more Energy to retreat, and no acceleration in the decklist. Both need the one attachment,
// so the retreat way is dropped: a switching card is the only way to the Active piece.

#[test]
fn with_switch_in_hand_the_line_switches_then_attaches() {
    let s = lucario(1, &[SWITCH], &[]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Switch", "attach Basic Fighting Energy"]);
}

#[test]
fn with_switch_only_in_the_deck_there_is_no_line_with_no_draw_but_switch_is_an_out() {
    // No draw is played (M6b 10): 0%, but the Active piece has a way left (Switch in the
    // deck), so no piece is named.
    let s = lucario(1, &[], &[(SWITCH, 1)]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 0.0);
    assert_eq!(no_way_of(&answer), None);
    let outs = outs_of(&answer);
    assert!(
        outs.contains(&(SWITCH.into(), OutPlace::Deck, OutKind::Named)),
        "{outs:?}"
    );
    // The Energy in the hand fills the short unit.
    assert!(
        outs.contains(&(FIGHTING.into(), OutPlace::Hand, OutKind::Named)),
        "{outs:?}"
    );
}

#[test]
fn the_outs_are_switching_cards_and_the_searches_that_find_them() {
    // Meowth ex benched searches for a Supporter: Kieran, whose switch the line picks (not its
    // first offered mode by position, by its effect). Switch is in the deck too. On the one
    // loop (M6b 17) the Energy Mega Lucario ex needs goes on first, a board play never held
    // back.
    let s = lucario(1, &[MEOWTH_EX], &[(KIERAN, 1), (SWITCH, 1)]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        [
            "attach Basic Fighting Energy",
            "bench Meowth ex",
            "(Meowth ex)",
            "(Kieran)",
            "Kieran",
            "(mode 0)",
            "(Mega Lucario ex)",
        ]
    );
    let outs = outs_of(&answer);
    for out in [
        (SWITCH.into(), OutPlace::Deck, OutKind::Named),
        (KIERAN.into(), OutPlace::Deck, OutKind::Named),
        (MEOWTH_EX.into(), OutPlace::Hand, OutKind::Search),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
    // No other card is a way: the Psychic Energy would only pay the dropped retreat.
    assert!(
        outs.iter()
            .all(|(p, _, _)| [SWITCH, KIERAN, MEOWTH_EX, FIGHTING].contains(&p.as_str()))
    );
}

// Before the first deck search (M6b 18): the search's `Prizes` chance makes the line, as for
// In hand. The cards not seen are 60 less the 7 dealt, the turn-1 draw and the later draws, 6
// of them prizes the player doesn't know.

#[test]
fn before_the_first_search_kieran_behind_meowth_exs_search_reaches_unless_both_are_prized() {
    // Meowth ex's search for a Supporter is the first look at the deck: Kieran's switch reaches
    // unless both Kieran are among the 6 prizes of the 49 unseen, C(47, 4) of C(49, 6).
    let s = lucario_before_a_search(
        1,
        &[MEOWTH_EX],
        &[(KIERAN, 2)],
        &[KIERAN, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA],
    );
    let (odds, answer) = checked(&s, &mega_brave());
    let closed_form = 1.0 - (6.0 * 5.0) / (49.0 * 48.0);
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
    let outs = outs_of(&answer);
    for out in [
        (KIERAN.into(), OutPlace::Deck, OutKind::Named),
        (MEOWTH_EX.into(), OutPlace::Hand, OutKind::Search),
    ] {
        assert!(outs.contains(&out), "{out:?} not in {outs:?}");
    }
}

#[test]
fn before_the_first_search_poke_pad_benches_a_solrock_unless_both_are_prized() {
    // "Solrock in play": Poké Pad finds one of the 2 Solrock among the 50 unseen cards, C(48, 4)
    // of C(50, 6) both prized.
    let s = lucario_before_a_search(
        1,
        &[],
        &[(SOLROCK, 2)],
        &[SOLROCK, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA, HARIYAMA],
    );
    let goal = Goal::InPlay {
        cards: CardGroup {
            names: Vec::new(),
            prints: vec![SOLROCK.into()],
        },
        at_least: 1,
        place: crate::solver::Place::InPlay,
    };
    let (odds, _) = checked(&s, &goal);
    let closed_form = 1.0 - (6.0 * 5.0) / (50.0 * 49.0);
    assert!(close(odds, closed_form), "{odds} vs {closed_form}");
}

#[test]
fn with_no_switching_card_and_no_retreat_way_it_is_0_at_once_naming_the_active_piece() {
    let s = lucario(1, &[], &[]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Mega Lucario ex".into(),
            part: 0,
            piece: Piece::Active,
        })
    );
    // The candidate is dead: none of its ways' cards is an out, not even the Energy in hand.
    assert_eq!(outs_of(&answer), []);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        unreachable!()
    };
    assert_eq!(tree.root, LineStep::End { reached: false });
}

#[test]
fn with_mega_brave_paid_the_attachment_pays_the_retreat() {
    // Mega Lucario ex has {F}{F}: the Energy piece is met, so the attachment is free for the
    // retreat way: attach to Riolu, retreat (discarding its 2 Energy) into Mega Lucario ex.
    let s = lucario(2, &[], &[]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line[0], "attach Basic Fighting Energy");
    assert_eq!(line[1], "retreat");
}

#[test]
fn acceleration_in_the_decklist_keeps_the_retreat_way() {
    // The Energy Attach Item puts the Fighting Energy from the discard pile onto Mega Lucario
    // ex on the Bench, so the attachment pays the retreat.
    let s = lucario(1, &[ENERGY_ATTACH_ITEM, FIGHTING], &[]);
    let spare = crate::cards::testing::in_hand(&s, FIGHTING)[0];
    let s = with_in_discard(&s, &[spare]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    let line = best_line(&s, &answer);
    assert_eq!(line[0], "Energy Attach Item");
    assert!(line.contains(&"retreat".to_string()), "{line:?}");
}

#[test]
fn with_acceleration_the_energy_piece_has_a_way_with_the_attachment_used() {
    // The attachment already used on Riolu: Mega Lucario ex's short Fighting comes from the
    // Energy Attach Item alone, and Switch puts it Active.
    let mut s = lucario(1, &[ENERGY_ATTACH_ITEM, SWITCH, FIGHTING], &[]);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    let spare = crate::cards::testing::in_hand(&s, FIGHTING)[0];
    let s = with_in_discard(&s, &[spare]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer)[0], "Energy Attach Item");
    // Without the Item, no way to the Energy piece: named with its units.
    let mut s = lucario(1, &[SWITCH], &[]);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 0.0);
    assert_eq!(
        no_way_of(&answer),
        Some(NoWay {
            name: "Mega Lucario ex".into(),
            part: 0,
            piece: Piece::Energy { units: 1 },
        })
    );
}

// Which Pokémon is X: each candidate an option.

/// Going second: Riolu Active with nothing attached, a second Riolu on the Bench with a
/// Fighting Energy, after a Poké Pad that found nothing; a Fighting Energy and Switch in hand.
fn two_riolu() -> Session<'static> {
    let list = [(RIOLU, 2), (FIGHTING, 2), (POKE_PAD, 1), (SWITCH, 1)];
    let opening = [RIOLU, RIOLU, FIGHTING, POKE_PAD, SWITCH, FIGHTING, HARIYAMA];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, &[HARIYAMA; 6], HARIYAMA);
    let bench = benched(&s, 0);
    attach(&mut s, FIGHTING, bench);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn each_riolu_is_valued_and_the_best_kept() {
    // Each candidate for X is a way of the pieces, so a goal's alternative on the one loop (M6b
    // 17): the Active one takes the attachment, the Benched one with its Energy is switched
    // in. Both reach; the first of equals, the Active one, is the line.
    let s = two_riolu();
    let (odds, answer) = checked(&s, &can_attack(RIOLU, "Accelerating Stab"));
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["attach Basic Fighting Energy"]);
}

// The attach rule: each Energy card in hand that fills a short unit is an option.

/// Going second: Riolu (SCR-81, Punch {F}{C}) Active with a Fighting Energy, after a Poké Pad
/// that found nothing; Enriching Energy, a Fighting and a Psychic Energy in hand.
fn punch_short_a_colorless() -> Session<'static> {
    let list = [
        (PUNCH_RIOLU, 1),
        (FIGHTING, 2),
        (ENRICHING, 1),
        (PSYCHIC, 1),
        (POKE_PAD, 1),
    ];
    let opening = [
        PUNCH_RIOLU,
        FIGHTING,
        ENRICHING,
        FIGHTING,
        POKE_PAD,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, PSYCHIC);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn enriching_and_basic_energy_are_each_an_option_for_a_colorless() {
    let s = punch_short_a_colorless();
    let (odds, answer) = checked(&s, &can_attack(PUNCH_RIOLU, "Punch"));
    assert_eq!(odds, 1.0);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        unreachable!()
    };
    let LineStep::Options { options, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    let mut picks: Vec<(OptionPlay, &str, f64)> = options
        .iter()
        .map(|o| (o.play, o.print.as_str(), o.odds))
        .collect();
    picks.sort_by(|a, b| a.1.cmp(b.1));
    assert_eq!(
        picks,
        [
            (OptionPlay::Attach, FIGHTING, 1.0),
            (OptionPlay::Attach, PSYCHIC, 1.0),
            (OptionPlay::Attach, ENRICHING, 1.0),
        ]
    );
    // Enriching's draw comes once Punch is paid: it isn't shown, the line ends at the
    // attachment, the goal reached (M6b 21).
    let enriching = options.iter().find(|o| o.print == ENRICHING).unwrap();
    let LineStep::Command { next, .. } = &*enriching.line else {
        panic!("{:?}", enriching.line);
    };
    assert_eq!(**next, LineStep::End { reached: true });
}

/// Going second: Riolu (SCR-81, Punch {F}{C}) Active with a Fighting Energy, after a Poké Pad
/// that found nothing; Enriching Energy the only Energy in hand.
fn punch_with_only_enriching() -> Session<'static> {
    let list = [(PUNCH_RIOLU, 1), (FIGHTING, 1), (ENRICHING, 1), (POKE_PAD, 1)];
    let opening = [
        PUNCH_RIOLU,
        FIGHTING,
        ENRICHING,
        POKE_PAD,
        HARIYAMA,
        HARIYAMA,
        HARIYAMA,
    ];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 0, &[HARIYAMA; 6], HARIYAMA);
    let riolu = active(&s);
    attach(&mut s, FIGHTING, riolu);
    next_turn(&mut s, HARIYAMA);
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn the_line_ends_at_enriching_energy_its_draw_after_the_goal_not_shown() {
    // Attached, Enriching Energy pays Punch; its draw comes after and isn't shown (M6b 21).
    // `solver-enriching-last-board.json`: the web's end to end test of the line's end.
    let s = punch_with_only_enriching();
    let (odds, answer) = checked(&s, &can_attack(PUNCH_RIOLU, "Punch"));
    assert_eq!(odds, 1.0);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        unreachable!()
    };
    let LineStep::Command {
        command, nodes, next, ..
    } = &tree.root
    else {
        panic!("{:?}", tree.root);
    };
    let enriching = crate::cards::testing::in_hand(&s, ENRICHING)[0];
    assert!(matches!(command, Command::AttachEnergy { card, .. } if *card == enriching));
    // Its action waits for the draw: no node.
    assert!(nodes.is_empty());
    assert_eq!(**next, LineStep::End { reached: true });
    super::line_rules::fixture("solver-enriching-last-board.json", s.record().to_json());
}

#[test]
fn a_choose_1_supporter_is_played_for_its_switching_mode_wherever_it_sits() {
    // The switch is the second mode: the line picks it by its effect.
    let s = lucario(1, &[DRAW_OR_SWITCH_SUPPORTER], &[]);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        [
            "Draw or Switch Supporter",
            "(mode 1)",
            "attach Basic Fighting Energy"
        ]
    );
}

// The builder's goals (ticket M6b 12): an `and` with an In hand part, and an `or` of two
// attackers.

#[test]
fn can_attack_mega_lucario_ex_and_rare_candy_in_hand_keeps_the_rare_candy() {
    // Rare Candy (MEG-125) in hand beside Switch: the line switches and attaches, and the Rare
    // Candy is still in hand at its end.
    const RARE_CANDY: &str = "MEG-125";
    let s = lucario(1, &[SWITCH, RARE_CANDY], &[]);
    let goal = Goal::And {
        parts: vec![
            mega_brave(),
            Goal::InHand {
                cards: CardGroup {
                    names: Vec::new(),
                    prints: vec![RARE_CANDY.into()],
                },
                at_least: 1,
            },
        ],
    };
    let (odds, answer) = checked(&s, &goal);
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Switch", "attach Basic Fighting Energy"]);
}

#[test]
fn an_or_of_two_attackers_takes_the_one_with_a_way() {
    // No switching card and no retreat way: Mega Brave alone is 0%, the Active piece with no
    // way. Riolu Active pays Accelerating Stab {F} with the turn's attachment, so the `or` is
    // 100%, and no piece is named.
    let s = lucario(1, &[], &[]);
    let (odds, _) = checked(&s, &mega_brave());
    assert_eq!(odds, 0.0);
    let either = Goal::Or {
        parts: vec![mega_brave(), can_attack(RIOLU, "Accelerating Stab")],
    };
    let (odds, answer) = checked(&s, &either);
    assert_eq!(odds, 1.0);
    assert_eq!(no_way_of(&answer), None);
    assert_eq!(best_line(&s, &answer), ["attach Basic Fighting Energy"]);
}

#[test]
fn the_web_fixtures_of_can_attack_boards_are_current() {
    // `solver-can-attack-board.json`: the web's end to end Can attack test. Mega Brave with
    // Switch in the hand, 100%; with no Switch (`solver-no-way-board.json`), 0%, the Active
    // piece with no way.
    let s = lucario(1, &[SWITCH], &[]);
    assert_eq!(checked(&s, &mega_brave()).0, 1.0);
    super::line_rules::fixture("solver-can-attack-board.json", s.record().to_json());
    let s = lucario(1, &[], &[]);
    let (_, answer) = checked(&s, &mega_brave());
    assert!(no_way_of(&answer).is_some());
    super::line_rules::fixture("solver-no-way-board.json", s.record().to_json());
}

// Options that read alike (#69): the same play of the same print collapse into the best; the
// kept one names its target only when their odds differ, and a lone option is no option.

/// Going second: Riolu Active with 2 Psychic Energy (its Retreat Cost of 2 paid), two Mega
/// Lucario ex on the Bench, the first with a Fighting Energy and the second with `on_second`
/// (0 or 1); a Fighting Energy in hand, after a Poké Pad that found nothing.
fn two_mega_lucario(on_second: u32) -> Session<'static> {
    let list = [
        (RIOLU, 3),
        (PSYCHIC, 2),
        (POKE_PAD, 1),
        (FIGHTING, 3),
        (MEGA_LUCARIO_EX, 2),
    ];
    let opening = [RIOLU, RIOLU, RIOLU, PSYCHIC, POKE_PAD, FIGHTING, HARIYAMA];
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 2, &[HARIYAMA; 6], PSYCHIC);
    let riolu = active(&s);
    attach(&mut s, PSYCHIC, riolu);
    next_turn(&mut s, MEGA_LUCARIO_EX);
    attach(&mut s, PSYCHIC, riolu);
    for i in 0..2 {
        let card = crate::cards::testing::in_hand(&s, MEGA_LUCARIO_EX)[0];
        let onto = benched(&s, i);
        s.submit(Command::Evolve { card, onto }).unwrap();
        if i == 0 {
            next_turn(&mut s, MEGA_LUCARIO_EX);
        }
    }
    let first = benched(&s, 0);
    attach(&mut s, FIGHTING, first);
    next_turn(&mut s, FIGHTING);
    if on_second == 1 {
        let second = benched(&s, 1);
        attach(&mut s, FIGHTING, second);
        next_turn(&mut s, FIGHTING);
    }
    play_first(&mut s, POKE_PAD);
    s
}

#[test]
fn two_alike_mega_lucario_with_equal_odds_leave_no_options_step() {
    // Either Mega Lucario ex with its Fighting Energy, retreated into, takes the one in hand
    // for Mega Brave {F}{F}: "Retreat into Mega Lucario ex" twice at 100%. They collapse into
    // the first, and one option left is no option: the line just retreats.
    let s = two_mega_lucario(1);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        unreachable!()
    };
    let LineStep::Command { command, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    assert_eq!(*command, Command::Retreat { to: benched(&s, 0) });
}

#[test]
fn alike_options_with_different_odds_keep_the_best_naming_its_target() {
    // The first Mega Lucario ex has a Fighting Energy: retreated into, the one in hand pays
    // Mega Brave {F}{F}. The second has none: one attachment leaves it a Fighting short. The
    // rules play the first (the second's line reaches nothing).
    let s = two_mega_lucario(0);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    let GoalAnswer::Odds { tree, .. } = &answer else {
        unreachable!()
    };
    let LineStep::Command { command, .. } = &tree.root else {
        panic!("{:?}", tree.root);
    };
    assert_eq!(*command, Command::Retreat { to: benched(&s, 0) });
    // Both retreats offered, with another option: the two read alike and collapse into the
    // first (100% against 0%), named by its place; the other option stays.
    let retreat = |to: Id, reached: bool| LineStep::Command {
        odds: if reached { 1.0 } else { 0.0 },
        command: Command::Retreat { to },
        nodes: Vec::new(),
        next: Box::new(LineStep::End { reached }),
    };
    let lines = vec![
        (
            OptionPlay::Retreat,
            MEGA_LUCARIO_EX.to_string(),
            retreat(benched(&s, 1), false),
        ),
        (
            OptionPlay::Retreat,
            MEGA_LUCARIO_EX.to_string(),
            retreat(benched(&s, 0), true),
        ),
        (
            OptionPlay::Play,
            SWITCH.to_string(),
            LineStep::End { reached: false },
        ),
    ];
    let LineStep::Options { options, .. } = crate::solver::rules::one_or_options(&s, lines) else {
        panic!("an options step");
    };
    let picks: Vec<_> = options
        .iter()
        .map(|o| (o.play, o.print.as_str(), o.odds, o.target.clone()))
        .collect();
    let target = OptionTarget {
        print: MEGA_LUCARIO_EX.into(),
        slot: Slot::Bench(1),
    };
    assert_eq!(
        picks,
        [
            (OptionPlay::Retreat, MEGA_LUCARIO_EX, 1.0, Some(target)),
            (OptionPlay::Play, SWITCH, 0.0, None),
        ]
    );
    // Equal odds: the first kept, its target not named.
    let lines = vec![
        (
            OptionPlay::Retreat,
            MEGA_LUCARIO_EX.to_string(),
            retreat(benched(&s, 1), true),
        ),
        (
            OptionPlay::Retreat,
            MEGA_LUCARIO_EX.to_string(),
            retreat(benched(&s, 0), true),
        ),
        (
            OptionPlay::Play,
            SWITCH.to_string(),
            LineStep::End { reached: false },
        ),
    ];
    let LineStep::Options { options, .. } = crate::solver::rules::one_or_options(&s, lines) else {
        panic!("an options step");
    };
    assert_eq!(options.len(), 2);
    assert_eq!(*options[0].line, retreat(benched(&s, 1), true));
    assert_eq!(options[0].target, None);
}

// Which copy (#90, `docs/solver.md`, "Which copy"): the switch and retreat ways take the
// Benched X short of the fewest units, even when another X is Active.

/// Going second: Mega Lucario ex Active with no Fighting Energy (Mega Brave {F}{F}: short 2),
/// a second Mega Lucario ex on the Bench with one (short 1), a Fighting Energy in hand, after a
/// Poké Pad that found nothing. With `retreat`, the Active also has 2 Psychic Energy (its
/// Retreat Cost of 2 paid) and there is no Switch; else Switch is in the hand.
fn active_short_2_benched_short_1(retreat: bool) -> Session<'static> {
    let third = if retreat { PSYCHIC } else { SWITCH };
    let list = [
        (RIOLU, 2),
        (FIGHTING, 2),
        (POKE_PAD, 1),
        (MEGA_LUCARIO_EX, 2),
        (third, if retreat { 2 } else { 1 }),
    ];
    let opening = [RIOLU, RIOLU, FIGHTING, POKE_PAD, third, HARIYAMA, HARIYAMA];
    let draw = if retreat { PSYCHIC } else { HARIYAMA };
    let mut s = your_turn_1_going_second(decklist(&list), &opening, 1, &[HARIYAMA; 6], draw);
    let first = active(&s);
    let second = benched(&s, 0);
    if retreat {
        attach(&mut s, PSYCHIC, first);
    }
    next_turn(&mut s, MEGA_LUCARIO_EX);
    let card = crate::cards::testing::in_hand(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: first }).unwrap();
    if retreat {
        attach(&mut s, PSYCHIC, first);
    }
    next_turn(&mut s, MEGA_LUCARIO_EX);
    let card = crate::cards::testing::in_hand(&s, MEGA_LUCARIO_EX)[0];
    s.submit(Command::Evolve { card, onto: second }).unwrap();
    attach(&mut s, FIGHTING, second);
    next_turn(&mut s, FIGHTING);
    play_first(&mut s, POKE_PAD);
    s
}

/// The best line's Energy attachments: where each goes.
fn attached_onto(answer: &GoalAnswer) -> Vec<Id> {
    let GoalAnswer::Odds { tree, .. } = answer else {
        panic!("already true");
    };
    let mut out = Vec::new();
    let mut step = &tree.root;
    loop {
        match step {
            LineStep::Command { command, next, .. } => {
                if let Command::AttachEnergy { onto, .. } = command {
                    out.push(*onto);
                }
                step = next;
            }
            LineStep::Choice { next, .. } => step = next,
            LineStep::Options { options, .. } => step = &options[0].line,
            _ => return out,
        }
    }
}

#[test]
fn the_switch_way_takes_the_benched_copy_short_of_one_though_another_is_active() {
    // The owner's board: the stay way can't reach (one attachment, short 2). Switch brings in
    // the Benched Mega Lucario ex and the Fighting Energy goes onto it: 100%.
    let s = active_short_2_benched_short_1(false);
    let second = benched(&s, 0);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    assert_eq!(best_line(&s, &answer), ["Switch", "attach Basic Fighting Energy"]);
    assert_eq!(attached_onto(&answer), [second]);
}

#[test]
fn the_retreat_way_takes_the_benched_copy_too() {
    // The Active's 2 Psychic Energy pay its retreat into the Benched Mega Lucario ex, which
    // takes the Fighting Energy: 100%.
    let s = active_short_2_benched_short_1(true);
    let second = benched(&s, 0);
    let (odds, answer) = checked(&s, &mega_brave());
    assert_eq!(odds, 1.0);
    assert_eq!(
        best_line(&s, &answer),
        ["retreat", "attach Basic Fighting Energy"]
    );
    assert_eq!(attached_onto(&answer), [second]);
}
