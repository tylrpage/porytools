//! Draws from your unknown deck as a chance (ticket M6 01, `docs/engine.md`, "Draws from an
//! unknown deck"): in a record from your view, a draw from your own deck whose contents
//! aren't known is a `Cards` chance over only the cards drawn, its odds from what you knew
//! at that node (`own_deck`). Through the engine's seam: a record node gives the draw's
//! chance and `Chance::probability`; a called draw writes the prints; every record passes
//! `check`.

use crate::cards::testing::*;
use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Pick, Reason, Session, UnknownDeck};
use crate::game::Print;
use crate::game::action::{ChangeKind, Coin};
use crate::game::record::Contents;

const LILLIES_DETERMINATION: &str = "MEG-119";
const MAKUHITA: &str = "MEG-72";
const RIOLU: &str = "MEG-76";
const FIGHTING: &str = "MEE-14";

fn deck() -> Contents {
    vec![
        (MAKUHITA.into(), 4),
        (RIOLU.into(), 4),
        (FIGHTING.into(), 48),
        (LILLIES_DETERMINATION.into(), 4),
    ]
}

const HAND: [&str; 7] = [MAKUHITA, RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING];

/// The pending chance, or a panic.
fn chance<'a>(s: &'a Session) -> &'a Chance {
    match s.pause() {
        Pause::Chance(chance) => chance,
        pause => panic!("{pause:?}"),
    }
}

fn p(prints_drawn: &[&str], s: &Session) -> f64 {
    chance(s).probability(&Outcome::Cards(prints(prints_drawn)))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

#[test]
fn before_any_search_the_draw_for_turn_is_a_chance_over_every_unseen_card() {
    // Going first, drawing Fighting Energy each turn, until 41 cards are left in your deck.
    let mut s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
    for _ in 0..5 {
        next_turn(&mut s, FIGHTING);
    }
    assert_eq!(s.state().players[0].deck.count, 41);
    let mut s = as_you_saw_it(&s, 0);

    s.submit(Command::EndTurn).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 1 });
    // 4 Lillie's Determination unseen among 41 in the deck and 6 prizes.
    assert!(close(p(&[LILLIES_DETERMINATION], &s), 4.0 / 47.0));
    // Fighting: 48 − 4 in the opening hand − 6 drawn = 38 unseen.
    assert!(close(p(&[FIGHTING], &s), 38.0 / 47.0));

    s.call(Outcome::Cards(prints(&[LILLIES_DETERMINATION]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert!(s.record().nodes.last().unwrap().called);
    // The record folds to the drawn print in your hand.
    let record = s.record();
    let state = crate::game::fold(record, record.main_line_end()).unwrap();
    let drawn = state.players[0]
        .hand
        .iter()
        .filter(|&&id| state.print_of(id) == Some(LILLIES_DETERMINATION))
        .count();
    assert_eq!(drawn, 1);
    assert_checks(&s);
}

#[test]
fn the_passive_opponents_draws_stay_unknown_with_no_pause() {
    let s = your_turn_1(deck(), &HAND, 0, &[FIGHTING; 6], FIGHTING);
    let mut s = as_you_saw_it(&s, 0);
    let before = s.record().nodes.len();
    s.submit(Command::EndTurn).unwrap();

    // The next pause is your draw; their turn went by with an unknown card drawn.
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 1 });
    let their_draws: Vec<_> = s.record().nodes[before..]
        .iter()
        .flat_map(|n| &n.action.changes)
        .filter_map(|c| match &c.kind {
            ChangeKind::Draw { player: 1, cards } => Some(cards.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(their_draws.len(), 1);
    assert!(their_draws[0].iter().all(|c| c.card.is_none()));
}

#[test]
fn a_rolled_draw_from_your_unknown_deck_is_one_the_chance_allows() {
    for seed in 0..20 {
        let s = your_turn_1_going_second(deck(), &LILLIE_HAND, 0, &[FIGHTING; 6], RIOLU);
        let seen = as_you_saw_it(&s, 0);
        let mut s = Session::at(
            cards(),
            seen.record().clone(),
            seen.record().main_line_end(),
            Some(1),
            seed,
        )
        .unwrap();
        let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
        s.submit(Command::PlayCard { card: lillie }).unwrap();
        let chance = chance(&s).clone();
        s.roll().unwrap();
        let hand: Vec<String> = s.state().players[0]
            .hand
            .iter()
            .map(|&id| s.state().print_of(id).unwrap().to_string())
            .collect();
        assert_eq!(hand.len(), 8);
        assert!(chance.probability(&Outcome::Cards(hand)) > 0.0);
        assert_checks(&s);
    }
}

const LILLIE_HAND: [&str; 7] = [
    MAKUHITA,
    LILLIES_DETERMINATION,
    RIOLU,
    RIOLU,
    FIGHTING,
    FIGHTING,
    FIGHTING,
];

/// Going second, from your view at your turn 1 (you drew Riolu), playing Lillie's
/// Determination: the 6 other cards of your hand (3 Riolu, 3 Fighting) go back into the deck
/// before any search, then its draw of 8.
fn lillies_draw() -> Session<'static> {
    let s = your_turn_1_going_second(deck(), &LILLIE_HAND, 0, &[FIGHTING; 6], RIOLU);
    let mut s = as_you_saw_it(&s, 0);
    let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(Command::PlayCard { card: lillie }).unwrap();
    s
}

#[test]
fn lillies_draw_after_shuffling_your_hand_back_knows_those_cards_are_in_the_deck() {
    let s = lillies_draw();
    let chance = chance(&s);
    assert_eq!(chance.kind, ChanceKind::Cards { player: 0, count: 8 });
    // 60 − 7 − 6 prizes − 1 drawn + 6 back = 52 in the deck; the 6 shuffled back are Known in
    // your deck; the rest of the pool is Not seen yet.
    assert_eq!(
        chance.unknown,
        Some(UnknownDeck {
            known: vec![(RIOLU.into(), 3), (FIGHTING.into(), 3)],
            deck: 52,
        })
    );
    let pool: u32 = chance.pool.iter().map(|(_, n)| n).sum();
    // Known 6, plus Not seen yet: 3 Makuhita, 1 Riolu, 45 Fighting, 3 Lillie's.
    assert_eq!(pool, 6 + 52);
}

#[test]
fn after_lillies_a_shuffled_back_card_is_likelier_to_be_drawn_than_a_not_seen_yet_card() {
    let mut s = lillies_draw();
    s.call(Outcome::Cards(prints(&[FIGHTING; 8]))).unwrap();
    assert_checks(&s);
    s.submit(Command::EndTurn).unwrap();

    // Your next draw: 44 in the deck. The 3 Riolu shuffled back are still Known in your deck
    // (only Fighting was drawn); the 3 Fighting may have been drawn, so no longer known. Not
    // seen yet: 3 Makuhita, 1 Riolu, 40 Fighting, 3 Lillie's = 47, filling 44 − 3 = 41
    // places. Each known copy is 1/44; each Not seen yet copy (41/47)/44.
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 1 });
    let over = 47.0 * 44.0;
    assert!(close(p(&[RIOLU], &s), (3.0 * 47.0 + 41.0) / over));
    assert!(close(p(&[MAKUHITA], &s), 3.0 * 41.0 / over));
    assert!(close(p(&[LILLIES_DETERMINATION], &s), 3.0 * 41.0 / over));
    assert!(close(p(&[FIGHTING], &s), 40.0 * 41.0 / over));

    s.call(Outcome::Cards(prints(&[RIOLU]))).unwrap();
    assert_eq!(in_hand(&s, RIOLU).len(), 1);
    assert_checks(&s);
}

const POFFIN: &str = "TEF-144";

#[test]
fn the_first_searchs_prizes_chance_never_prizes_a_shuffled_back_card() {
    let deck = vec![
        (MAKUHITA.into(), 4),
        (RIOLU.into(), 4),
        (FIGHTING.into(), 44),
        (LILLIES_DETERMINATION.into(), 4),
        (POFFIN.into(), 4),
    ];
    let s = your_turn_1_going_second(deck, &LILLIE_HAND, 0, &[FIGHTING; 6], RIOLU);
    let mut s = as_you_saw_it(&s, 0);
    let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(Command::PlayCard { card: lillie }).unwrap();
    // 3 Riolu go back into the deck and none is drawn: they're Known in your deck, and 1
    // Riolu is Not seen yet.
    let mut drawn = vec![POFFIN];
    drawn.extend([FIGHTING; 7]);
    s.call(Outcome::Cards(prints(&drawn))).unwrap();
    next_turn(&mut s, FIGHTING);

    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Prizes { player: 0, count: 6 });
    let two_riolu = Outcome::Cards(prints(&[RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING]));
    assert_eq!(chance(&s).probability(&two_riolu), 0.0);
    assert_eq!(s.call(two_riolu), Err(Reason::NotPossible));

    // One Riolu prize is possible: the Not seen yet one.
    s.call(Outcome::Cards(prints(&[
        RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING, FIGHTING,
    ])))
    .unwrap();
    // The deck you look at holds the 3 shuffled back.
    let looked = s
        .record()
        .nodes
        .iter()
        .flat_map(|n| &n.action.changes)
        .find_map(|c| match &c.kind {
            ChangeKind::LookAtDeck { contents, .. } => contents.clone(),
            _ => None,
        })
        .expect("a look at the deck with its contents");
    assert!(looked.contains(&(RIOLU.into(), 3)), "{looked:?}");
    assert_checks(&s);
}

#[test]
fn a_new_game_from_your_view_draws_the_opening_hand_and_mulligans_as_chances_and_deals_prizes_face_down() {
    let mut s = Session::new_game_from_your_view(cards(), deck(), 1);
    assert_eq!(s.record().viewpoint, crate::game::Viewer::Player(0));
    s.answer(&[Pick::Coin(Coin::Heads)]).unwrap();
    s.call(Outcome::Coin(Coin::Heads)).unwrap();
    s.answer(&[Pick::Player(0)]).unwrap();

    // The opening 7: from your whole decklist.
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 7 });
    assert_eq!(chance(&s).pool, deck());
    let no_basic = [
        LILLIES_DETERMINATION,
        LILLIES_DETERMINATION,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
        FIGHTING,
    ];
    s.call(Outcome::Cards(prints(&no_basic))).unwrap();

    // A mulligan: the hand goes back, and the redraw is the same chance.
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 7 });
    assert_eq!(chance(&s).pool, deck());
    s.call(Outcome::Cards(prints(&HAND))).unwrap();
    let dealt = s.state().players[0].hand.clone();
    s.submit(Command::PlaceStart {
        active: Some(dealt[0]),
        bench: Vec::new(),
    })
    .unwrap();
    // The passive opponent declines the extra draw for your mulligan.
    s.answer(&[Pick::Count(0)]).unwrap();

    // Prizes face down with no chance; the draw for turn is from a deck you don't know:
    // 60 − 7 = 53 cards unseen, all Not seen yet, 47 in the deck.
    let me = &s.state().players[0];
    assert_eq!(me.prizes.len(), 6);
    assert!(me.prizes.iter().all(|&id| s.state().print_of(id).is_none()));
    assert_eq!(me.deck.contents, None);
    assert_eq!(me.deck.count, 47);
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 1 });
    // Makuhita: 4 − the Active = 3 among the 53 unseen.
    assert!(close(p(&[MAKUHITA], &s), 3.0 / 53.0));
    s.call(Outcome::Cards(prints(&[MAKUHITA]))).unwrap();
    assert_eq!(s.pause(), &Pause::Commands(0));
    assert_checks(&s);
}

const BUDEW: &str = "PRE-4"; // Basic, 30 HP
const DREEPY: &str = "TWM-128"; // Basic, 70 HP

#[test]
fn after_the_first_search_unnamed_prizes_are_blanks_so_a_search_finds_the_last_unseen_copy() {
    // Your only Budew is really a prize, but the log never names your prizes.
    let deck = vec![
        (MAKUHITA.into(), 4),
        (BUDEW.into(), 1),
        (DREEPY.into(), 2),
        (POFFIN.into(), 4),
        (FIGHTING.into(), 49),
    ];
    let hand = [MAKUHITA, POFFIN, POFFIN, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let mut prizes = vec![BUDEW];
    prizes.extend([FIGHTING; 5]);
    let mut s = your_turn_1(deck, &hand, 0, &prizes, FIGHTING);
    // Your first search: Poffin, taking nothing.
    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    s.answer(&[]).unwrap();
    let mut s = as_a_log_saw_it(&s, 0);

    // The second Poffin offers the Budew: it counts as in your deck.
    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    let Pause::Choice(search) = s.pause().clone() else {
        panic!("{:?}", s.pause());
    };
    assert!(search.options.contains(&Pick::Print(BUDEW.into())), "{search:?}");
    s.answer(&[Pick::Print(BUDEW.into())]).unwrap();
    let bench = &s.state().players[0].bench;
    assert_eq!(s.state().print_of(bench[0].stack[0]), Some(BUDEW));
    assert_checks(&s);
}

/// Every order of a multiset of prints, each once.
fn orders(prints: &[Print]) -> Vec<Vec<Print>> {
    if prints.is_empty() {
        return vec![Vec::new()];
    }
    let mut out = Vec::new();
    let mut tried: Vec<&Print> = Vec::new();
    for (i, first) in prints.iter().enumerate() {
        if tried.contains(&first) {
            continue;
        }
        tried.push(first);
        let mut rest = prints.to_vec();
        rest.remove(i);
        for mut order in orders(&rest) {
            order.insert(0, first.clone());
            out.push(order);
        }
    }
    out
}

/// A chance's outcomes as sets: each set's chance is the sum of its orders' chances
/// (`probability`, in order for a draw), and the sets' chances sum to 1.
fn assert_set_outcomes(chance: &Chance) {
    let ordered = matches!(chance.kind, ChanceKind::Cards { .. });
    let mut seen: Vec<Vec<Print>> = Vec::new();
    let mut sum = 0.0;
    for (outcome, p) in chance.outcomes() {
        let Outcome::Cards(prints) = &outcome else {
            panic!("{outcome:?}");
        };
        let mut sorted = prints.clone();
        sorted.sort();
        assert!(!seen.contains(&sorted), "{sorted:?} twice");
        seen.push(sorted);
        let expected: f64 = if ordered {
            orders(prints)
                .into_iter()
                .map(|o| chance.probability(&Outcome::Cards(o)))
                .sum()
        } else {
            chance.probability(&outcome)
        };
        assert!(close(p, expected), "{prints:?}: {p} vs {expected}");
        assert!(p > 0.0);
        sum += p;
    }
    assert!(close(sum, 1.0), "{sum}");
}

#[test]
fn a_draw_from_an_unknown_deck_has_one_outcome_per_set_of_prints() {
    // Lillie's draw of 8 with 6 cards Known in your deck and the rest Not seen yet.
    let s = lillies_draw();
    assert!(chance(&s).unknown.is_some());
    assert_set_outcomes(chance(&s));
}

#[test]
fn a_draw_from_a_known_deck_has_one_outcome_per_set_of_prints() {
    // All-seeing: Lillie's draw of 8 from a deck whose contents are known.
    let mut s = your_turn_1_going_second(deck(), &LILLIE_HAND, 0, &[FIGHTING; 6], RIOLU);
    let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(Command::PlayCard { card: lillie }).unwrap();
    assert!(chance(&s).unknown.is_none());
    assert_set_outcomes(chance(&s));
}

#[test]
fn the_first_searchs_prizes_chance_has_one_outcome_per_set_of_prints() {
    let deck = vec![
        (MAKUHITA.into(), 4),
        (RIOLU.into(), 4),
        (FIGHTING.into(), 44),
        (POFFIN.into(), 4),
        (LILLIES_DETERMINATION.into(), 4),
    ];
    let hand = [MAKUHITA, POFFIN, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let s = your_turn_1(deck, &hand, 0, &[FIGHTING; 6], FIGHTING);
    let mut s = as_you_saw_it(&s, 0);
    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    assert!(matches!(chance(&s).kind, ChanceKind::Prizes { .. }));
    assert_set_outcomes(chance(&s));
}

#[test]
fn a_coin_flip_has_two_outcomes_at_one_half() {
    let chance = Chance {
        kind: ChanceKind::CoinFlip,
        pool: Vec::new(),
        unknown: None,
    };
    assert_eq!(
        chance.outcomes(),
        vec![
            (Outcome::Coin(Coin::Heads), 0.5),
            (Outcome::Coin(Coin::Tails), 0.5)
        ]
    );
}
