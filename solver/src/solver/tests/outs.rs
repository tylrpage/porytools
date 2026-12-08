//! The goal's outs (ticket M6 22) on small boards, from the cards' text.

use super::*;
use crate::engine::{Command, Session};
use crate::solver::{OutKind, OutPlace, outs};

const NIGHT_STRETCHER: &str = "ASC-196"; // A Pokémon or Basic Energy from the discard pile
const LILLIES: &str = "ASC-192"; // Shuffle your hand in, draw 6 (8 with 6 prizes)
const MEOWTH_EX: &str = "POR-62"; // Benched from the hand: search for a Supporter

/// The goal's outs in the deck at the session's last node, by print with their kind.
fn outs_now(s: &Session, goal: &Goal) -> Vec<(String, OutKind)> {
    let record = s.record();
    let found = outs(cards(), record, record.main_line_end(), goal).unwrap();
    found
        .outs
        .into_iter()
        .filter(|o| o.place == OutPlace::Deck)
        .map(|o| (o.print, o.kind))
        .collect()
}

fn is_out(s: &Session, goal: &Goal, print: &str) -> bool {
    outs_now(s, goal).iter().any(|(p, _)| p == print)
}

fn deck_with(extra: &[(&str, u32)]) -> Contents {
    let mut deck: Contents = vec![(RIOLU.into(), 4), (MAKUHITA.into(), 4)];
    deck.extend(extra.iter().map(|(p, n)| (p.to_string(), *n)));
    let fighting = 60 - deck.iter().map(|(_, n)| n).sum::<u32>();
    deck.push((FIGHTING.into(), fighting));
    deck
}

#[test]
fn night_stretcher_is_an_out_only_while_a_goal_card_is_in_the_discard_pile() {
    let hand = [MAKUHITA, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1(
        deck_with(&[(NIGHT_STRETCHER, 4)]),
        &hand,
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let riolu = crate::cards::testing::in_hand(&s, RIOLU)[0];
    assert!(
        !is_out(&s, &in_hand(RIOLU, 2), NIGHT_STRETCHER),
        "no Riolu in the discard pile"
    );
    let s = with_in_discard(&s, &[riolu]);
    assert!(
        outs_now(&s, &in_hand(RIOLU, 1)).contains(&(NIGHT_STRETCHER.into(), OutKind::Recovery)),
        "Riolu in the discard pile"
    );
}

#[test]
fn a_drawing_supporter_is_an_out_until_the_turns_supporter_is_played() {
    let hand = [
        MAKUHITA,
        BLANK_SUPPORTER,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let mut s = your_turn_1_going_second(
        deck_with(&[(LILLIES, 4), (BLANK_SUPPORTER, 1)]),
        &hand,
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let goal = in_hand(RIOLU, 1);
    assert!(outs_now(&s, &goal).contains(&(LILLIES.into(), OutKind::Draw)));
    let card = crate::cards::testing::in_hand(&s, BLANK_SUPPORTER)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    assert!(!is_out(&s, &goal, LILLIES), "the Supporter is played");
}

#[test]
fn a_search_is_an_out_while_it_can_find_an_out() {
    // Meowth ex searches for a Supporter: an out while Lillie's Determination (which draws)
    // is one, so until the turn's Supporter is played; never with only a blank Supporter to
    // find. And it's an out for a goal naming a Supporter, as any search for a goal card.
    let hand = [
        MAKUHITA,
        BLANK_SUPPORTER,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    let deck = deck_with(&[(LILLIES, 4), (MEOWTH_EX, 1), (BLANK_SUPPORTER, 1)]);
    let mut s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let riolu = in_hand(RIOLU, 1);
    assert!(outs_now(&s, &riolu).contains(&(MEOWTH_EX.into(), OutKind::Search)));
    assert!(outs_now(&s, &in_hand(LILLIES, 1)).contains(&(MEOWTH_EX.into(), OutKind::Search)));
    let card = crate::cards::testing::in_hand(&s, BLANK_SUPPORTER)[0];
    s.submit(Command::PlayCard { card }).unwrap();
    assert!(!is_out(&s, &riolu, MEOWTH_EX), "the Supporter is played");

    let deck = deck_with(&[(MEOWTH_EX, 1), (BLANK_SUPPORTER, 2)]);
    let s = your_turn_1_going_second(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    assert!(!is_out(&s, &riolu, MEOWTH_EX), "only a blank Supporter to find");
}

#[test]
fn a_result_carries_the_goals_outs() {
    let hand = [
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let s = your_turn_1(
        deck_with(&[(ULTRA_BALL, 4)]),
        &hand,
        0,
        &[FIGHTING; 6],
        ULTRA_BALL,
    );
    let record = s.record();
    let goal = in_hand(RIOLU, 1);
    let at = record.main_line_end();
    let answer = crate::solver::line_tree(cards(), record, at, &goal, Horizon::ThisTurn).unwrap();
    let crate::solver::GoalAnswer::Odds { outs: shown, .. } = answer else {
        panic!("already true");
    };
    assert_eq!(shown, outs(cards(), record, at, &goal).unwrap());
    // Ultra Ball's two discards are a cost by count: no Energy is an out by paying it. The
    // Ultra Ball drawn this turn is one in the hand (ticket M6a 17).
    let prints: Vec<(&str, OutPlace)> = shown.outs.iter().map(|o| (o.print.as_str(), o.place)).collect();
    assert_eq!(
        prints,
        [
            (RIOLU, OutPlace::Deck),
            (ULTRA_BALL, OutPlace::Deck),
            (ULTRA_BALL, OutPlace::Hand)
        ]
    );
}

#[test]
fn a_second_copy_of_a_once_a_turn_ability_isnt_an_out() {
    // Lunar Cycle: "You can't use more than 1 Lunar Cycle Ability each turn." With a Lunatone
    // on the Bench, another drawn can't use it again (owner, 2026-12-03); with none in play,
    // a Lunatone drawn can.
    const LUNATONE: &str = "ASC-105";
    const SOLROCK: &str = "MEG-75";
    let deck = deck_with(&[(LUNATONE, 3), (SOLROCK, 2)]);
    let hand = [
        MAKUHITA, LUNATONE, LUNATONE, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let riolu = in_hand(RIOLU, 1);
    let s = your_turn_1(deck.clone(), &hand, 1, &[FIGHTING; 6], FIGHTING);
    assert!(!is_out(&s, &riolu, LUNATONE), "a Lunatone is on the Bench");
    let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    assert!(
        outs_now(&s, &riolu).contains(&(LUNATONE.into(), OutKind::Draw)),
        "no Lunatone in play"
    );
}

#[test]
fn a_second_lunatone_left_out_of_the_outs_gives_the_same_odds() {
    // Solrock Active and Lunatone on the Bench; two more Lunatone in the deck aren't outs for
    // "Hariyama in hand" (rule 1), so their class isn't tracked. Same odds, a smaller search.
    let without = SpeedUps {
        ability_copies: false,
        ..SpeedUps::ALL
    };
    super::small_boards::rule_test("Lunar Cycle after Fighting Gong", &["Hariyama"], without);
}

#[test]
fn the_energy_lunar_cycle_discards_is_an_out_until_lunar_cycle_is_used() {
    // Solrock Active, Lunatone on the Bench: Lunar Cycle can still be used this turn, so the
    // Basic Fighting Energy it discards is an out of its own kind, a requirement (Solrock,
    // already in play, isn't). Once Lunar Cycle is used, the Energy isn't an out any more.
    const LUNATONE: &str = "ASC-105";
    const SOLROCK: &str = "MEG-75";
    let deck = deck_with(&[(LUNATONE, 1), (SOLROCK, 1)]);
    let hand = [
        SOLROCK, LUNATONE, FIGHTING, FIGHTING, MAKUHITA, MAKUHITA, MAKUHITA,
    ];
    let mut s = your_turn_1(deck, &hand, 1, &[FIGHTING; 6], FIGHTING);
    let requirements = |s: &Session| -> Vec<String> {
        outs_now(s, &in_hand(RIOLU, 1))
            .into_iter()
            .filter(|(_, kind)| *kind == OutKind::Requirement)
            .map(|(print, _)| print)
            .collect()
    };
    assert_eq!(requirements(&s), [FIGHTING.to_string()]);
    let pokemon = s.state().players[0].bench[0].stack[0];
    s.submit(Command::UseAbility { pokemon }).unwrap();
    // Discard the Energy, then draw 3.
    while let crate::engine::Pause::Choice(choice) = s.pause().clone() {
        s.answer(&choice.options[..choice.min as usize]).unwrap();
    }
    s.call(crate::engine::Outcome::Cards(crate::cards::testing::prints(
        &[FIGHTING; 3],
    )))
    .unwrap();
    assert!(matches!(s.pause(), crate::engine::Pause::Commands(_)));
    assert!(
        !is_out(&s, &in_hand(RIOLU, 1), FIGHTING),
        "{:?}",
        outs_now(&s, &in_hand(RIOLU, 1))
    );
}

#[test]
fn the_web_fixtures_of_an_answer_with_a_requirement_out_are_current() {
    // `solver-lunar-cycle-board.json` and `solver-lunar-cycle-answer.json`: the web's outs line
    // test. Solrock Active, Lunatone on the Bench with Lunar Cycle still to use, "Riolu in
    // hand": the Basic Fighting Energy Lunar Cycle discards is among the outs.
    const LUNATONE: &str = "ASC-105";
    const SOLROCK: &str = "MEG-75";
    let deck = deck_with(&[(LUNATONE, 1), (SOLROCK, 1)]);
    let hand = [
        SOLROCK, LUNATONE, FIGHTING, FIGHTING, MAKUHITA, MAKUHITA, MAKUHITA,
    ];
    let s = your_turn_1(deck, &hand, 1, &[FIGHTING; 6], FIGHTING);
    let answer = super::line_rules::answer(&s, &in_hand(RIOLU, 1));
    let crate::solver::GoalAnswer::Odds { outs: shown, .. } = &answer else {
        panic!("already true");
    };
    assert_eq!(shown.kind_of(FIGHTING), Some(OutKind::Requirement));
    super::line_rules::fixture("solver-lunar-cycle-board.json", s.record().to_json());
    super::line_rules::fixture(
        "solver-lunar-cycle-answer.json",
        serde_json::to_string(&answer).unwrap(),
    );
}

#[test]
fn a_goal_card_in_the_hand_is_listed_as_an_out_there() {
    // "2 Riolu in hand" with one Riolu in hand (owner, 2026-12-04): the result lists it in
    // the hand as well as the Riolu in the deck.
    let hand = [MAKUHITA, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1(deck_with(&[]), &hand, 0, &[FIGHTING; 6], FIGHTING);
    let record = s.record();
    let found = outs(cards(), record, record.main_line_end(), &in_hand(RIOLU, 2)).unwrap();
    let listed: Vec<(&str, OutKind, OutPlace)> = found
        .outs
        .iter()
        .map(|o| (o.print.as_str(), o.kind, o.place))
        .collect();
    assert_eq!(
        listed,
        [
            (RIOLU, OutKind::Named, OutPlace::Deck),
            (RIOLU, OutKind::Named, OutPlace::Hand)
        ]
    );
}

#[test]
fn enriching_energy_is_a_draw_out_and_telepathic_psychic_energy_a_search_out_for_a_basic_psychic_in_play() {
    // Attach triggers, read by DSL word: Enriching Energy draws 4; Telepathic Psychic Energy
    // searches for up to 2 Basic Psychic Pokémon onto the Bench, so it finds Abra for "Abra in
    // play", never for a goal in the hand.
    const ENRICHING: &str = "SSP-191";
    const TELEPATHIC: &str = "POR-88";
    const ABRA: &str = "MEG-54";
    let hand = [
        MAKUHITA, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ];
    let s = your_turn_1(
        deck_with(&[(ENRICHING, 1), (TELEPATHIC, 4), (ABRA, 4)]),
        &hand,
        0,
        &[FIGHTING; 6],
        FIGHTING,
    );
    let in_play = Goal::InPlay {
        cards: CardGroup {
            names: vec!["Abra".into()],
            prints: Vec::new(),
        },
        at_least: 1,
        place: crate::solver::Place::InPlay,
    };
    let found = outs_now(&s, &in_play);
    assert!(found.contains(&(ENRICHING.into(), OutKind::Draw)), "{found:?}");
    assert!(found.contains(&(TELEPATHIC.into(), OutKind::Search)), "{found:?}");
    let found = outs_now(&s, &in_hand(ABRA, 1));
    assert!(found.contains(&(ENRICHING.into(), OutKind::Draw)), "{found:?}");
    assert!(!found.iter().any(|(p, _)| p == TELEPATHIC), "{found:?}");
}
