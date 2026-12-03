//! Exact draws after seen cards go back into the deck (ticket M6 30, `docs/engine.md`, "Exact
//! after seen cards go back in"). Through the engine's seam: a record from your view at a
//! draw or a first search gives a chance, whose outcomes are checked against a brute-force
//! oracle that deals the prizes every way from the physical cards, follows each card through
//! the shuffles back and the draws, and counts.

use std::collections::{BTreeMap, HashMap};

use crate::cards::testing::*;
use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Session};
use crate::game::Viewer;
use crate::game::action::{ChangeKind, Loc, Zone};
use crate::game::record::Contents;

const LILLIES_DETERMINATION: &str = "MEG-119";
const MAKUHITA: &str = "MEG-72";
const RIOLU: &str = "MEG-76";
const FIGHTING: &str = "MEE-14";
const POFFIN: &str = "TEF-144";

/// A small deck, so the oracle can deal the prizes every way.
const DECK: [(&str, u32); 5] = [
    (MAKUHITA, 3),
    (RIOLU, 4),
    (FIGHTING, 7),
    (LILLIES_DETERMINATION, 2),
    (POFFIN, 3),
];

fn deck() -> Contents {
    DECK.iter().map(|(p, n)| (p.to_string(), *n)).collect()
}

/// A set of prints, sorted: the outcome of a draw (in any order) or of the prizes.
type Set = Vec<String>;

/// Where each physical card is: its print, and bit masks of the cards in the prizes, the
/// deck and the hand. Every card is in one place; cards in none are in play or discarded.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct World {
    prizes: u32,
    deck: u32,
    hand: u32,
}

/// Every world the player could be in, from what they saw, each with its chance.
struct Oracle {
    prints: Vec<&'static str>,
    worlds: HashMap<World, f64>,
}

fn bits(mask: u32) -> impl Iterator<Item = usize> {
    (0..32).filter(move |i| mask & (1 << i) != 0)
}

/// Every subset of `count` of the cards in `mask`.
fn subsets(mask: u32, count: usize) -> Vec<u32> {
    let cards: Vec<usize> = bits(mask).collect();
    let mut out = Vec::new();
    fn go(cards: &[usize], count: usize, chosen: u32, out: &mut Vec<u32>) {
        if count == 0 {
            out.push(chosen);
            return;
        }
        for (i, &c) in cards.iter().enumerate() {
            go(&cards[i + 1..], count - 1, chosen | (1 << c), out);
        }
    }
    go(&cards, count, 0, &mut out);
    out
}

impl Oracle {
    /// The opening hand known, the prizes 6 of the other cards, every 6 equally likely.
    fn deal(hand: &[&str]) -> Oracle {
        let prints: Vec<&'static str> = DECK
            .iter()
            .flat_map(|(p, n)| std::iter::repeat_n(*p, *n as usize))
            .collect();
        let mut in_hand = 0u32;
        for print in hand {
            let id = (0..prints.len())
                .find(|&i| prints[i] == *print && in_hand & (1 << i) == 0)
                .expect("the hand is in the deck");
            in_hand |= 1 << id;
        }
        let rest = ((1u32 << prints.len()) - 1) & !in_hand;
        let worlds = subsets(rest, 6)
            .into_iter()
            .map(|prizes| {
                let world = World {
                    prizes,
                    deck: rest & !prizes,
                    hand: in_hand,
                };
                (world, 1.0)
            })
            .collect();
        let mut oracle = Oracle { prints, worlds };
        oracle.normalize();
        oracle
    }

    fn normalize(&mut self) {
        let total: f64 = self.worlds.values().sum();
        assert!(total > 0.0, "nothing the player saw is possible");
        self.worlds.values_mut().for_each(|w| *w /= total);
    }

    fn set_of(&self, mask: u32) -> Set {
        let mut set: Set = bits(mask).map(|i| self.prints[i].to_string()).collect();
        set.sort();
        set
    }

    /// The chance of each set of `count` cards drawn from the deck.
    fn draws(&self, count: usize) -> BTreeMap<Set, f64> {
        let mut out = BTreeMap::new();
        for (world, w) in &self.worlds {
            let ways = subsets(world.deck, count);
            let each = w / ways.len() as f64;
            for drawn in ways {
                *out.entry(self.set_of(drawn)).or_default() += each;
            }
        }
        out
    }

    /// The player draws these prints: only the worlds where they could, each card drawn into
    /// the hand.
    fn draw(&mut self, prints: &[&str]) {
        let mut wanted: Set = prints.iter().map(|p| p.to_string()).collect();
        wanted.sort();
        let mut next: HashMap<World, f64> = HashMap::new();
        for (world, w) in &self.worlds {
            let ways = subsets(world.deck, prints.len());
            let each = w / ways.len() as f64;
            for drawn in ways.into_iter().filter(|&d| self.set_of(d) == wanted) {
                let after = World {
                    deck: world.deck & !drawn,
                    hand: world.hand | drawn,
                    ..*world
                };
                *next.entry(after).or_default() += each;
            }
        }
        self.worlds = next;
        self.normalize();
    }

    /// A card of this print leaves the hand (played, or put in play).
    fn leaves_hand(&mut self, print: &str) {
        let worlds = std::mem::take(&mut self.worlds);
        for (world, w) in worlds {
            let id = bits(world.hand)
                .find(|&i| self.prints[i] == print)
                .expect("the card is in the hand");
            let after = World {
                hand: world.hand & !(1 << id),
                ..world
            };
            *self.worlds.entry(after).or_default() += w;
        }
    }

    /// The whole hand is shuffled into the deck.
    fn hand_into_deck(&mut self) {
        let worlds = std::mem::take(&mut self.worlds);
        for (world, w) in worlds {
            let after = World {
                deck: world.deck | world.hand,
                hand: 0,
                ..world
            };
            *self.worlds.entry(after).or_default() += w;
        }
    }

    /// The player takes a Prize card, any of them equally likely, and sees it's this print.
    fn take_prize(&mut self, print: &str) {
        let mut next: HashMap<World, f64> = HashMap::new();
        for (world, w) in &self.worlds {
            let each = w / world.prizes.count_ones() as f64;
            for id in bits(world.prizes).filter(|&i| self.prints[i] == print) {
                let after = World {
                    prizes: world.prizes & !(1 << id),
                    hand: world.hand | (1 << id),
                    ..*world
                };
                *next.entry(after).or_default() += each;
            }
        }
        self.worlds = next;
        self.normalize();
    }

    /// The chance of each set of prizes.
    fn prizes(&self) -> BTreeMap<Set, f64> {
        let mut out = BTreeMap::new();
        for (world, w) in &self.worlds {
            *out.entry(self.set_of(world.prizes)).or_default() += w;
        }
        out
    }
}

/// The pending chance, or a panic.
fn chance<'a>(s: &'a Session) -> &'a Chance {
    match s.pause() {
        Pause::Chance(chance) => chance,
        pause => panic!("{pause:?}"),
    }
}

/// The chance's outcomes as sets, each with its chance.
fn engine_sets(chance: &Chance) -> BTreeMap<Set, f64> {
    chance
        .outcomes()
        .into_iter()
        .map(|(outcome, p)| {
            let Outcome::Cards(mut prints) = outcome else {
                panic!("{outcome:?}");
            };
            prints.sort();
            (prints, p)
        })
        .collect()
}

fn assert_agree(engine: &BTreeMap<Set, f64>, oracle: &BTreeMap<Set, f64>) {
    for (set, &p) in oracle.iter().filter(|(_, p)| **p > 1e-15) {
        let q = engine.get(set).copied().unwrap_or(0.0);
        assert!((p - q).abs() < 1e-12, "{set:?}: engine {q}, oracle {p}");
    }
    for (set, &q) in engine {
        let p = oracle.get(set).copied().unwrap_or(0.0);
        assert!((p - q).abs() < 1e-12, "{set:?}: engine {q}, oracle {p}");
    }
}

fn call(s: &mut Session, oracle: &mut Oracle, drawn: &[&str]) {
    s.call(Outcome::Cards(prints(drawn))).unwrap();
    oracle.draw(drawn);
}

#[test]
fn with_seen_cards_shuffled_back_the_draws_and_the_first_search_agree_with_brute_force() {
    // Going second: Makuhita Active, you draw Riolu, then Lillie's Determination shuffles the
    // other 6 cards of your hand (3 Riolu, 3 Fighting) back and draws 8.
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
        POFFIN,
        POFFIN,
    ];
    let s = your_turn_1_going_second(deck(), &hand, 0, &prizes, RIOLU);
    let mut s = as_you_saw_it(&s, 0);
    let mut oracle = Oracle::deal(&hand);
    oracle.leaves_hand(MAKUHITA);
    oracle.draw(&[RIOLU]);

    let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(Command::PlayCard { card: lillie }).unwrap();
    oracle.leaves_hand(LILLIES_DETERMINATION);
    oracle.hand_into_deck();
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 8 });
    assert_agree(&engine_sets(chance(&s)), &oracle.draws(8));
    call(
        &mut s,
        &mut oracle,
        &[
            POFFIN, RIOLU, RIOLU, FIGHTING, FIGHTING, FIGHTING, MAKUHITA, FIGHTING,
        ],
    );

    // Your next draw for turn, then Poffin's search: which cards are your prizes.
    s.submit(Command::EndTurn).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Cards { player: 0, count: 1 });
    assert_agree(&engine_sets(chance(&s)), &oracle.draws(1));
    call(&mut s, &mut oracle, &[RIOLU]);

    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Prizes { player: 0, count: 6 });
    assert_agree(&engine_sets(chance(&s)), &oracle.prizes());
}

#[test]
fn a_prize_taken_before_the_first_search_after_a_shuffle_back_agrees_with_brute_force() {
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
        POFFIN,
        POFFIN,
    ];
    let s = your_turn_1_going_second(deck(), &hand, 0, &prizes, RIOLU);
    let mut s = as_you_saw_it(&s, 0);
    let mut oracle = Oracle::deal(&hand);
    oracle.leaves_hand(MAKUHITA);
    oracle.draw(&[RIOLU]);
    let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(Command::PlayCard { card: lillie }).unwrap();
    oracle.leaves_hand(LILLIES_DETERMINATION);
    oracle.hand_into_deck();
    call(
        &mut s,
        &mut oracle,
        &[
            POFFIN,
            MAKUHITA,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            FIGHTING,
            LILLIES_DETERMINATION,
        ],
    );

    // A Prize card into your hand, seen to be a Fighting Energy (written by hand: nothing is Knocked Out).
    let prize = s.state().players[0].prizes[0];
    let mut s = with_changes(
        &s,
        vec![
            ChangeKind::Move {
                cards: vec![prize],
                to: Loc {
                    zone: Zone::Hand,
                    player: None,
                },
            },
            ChangeKind::Reveal {
                cards: [(prize, FIGHTING.to_string())].into(),
                to: Viewer::Player(0),
            },
        ],
    );
    oracle.take_prize(FIGHTING);

    s.submit(Command::EndTurn).unwrap();
    assert_agree(&engine_sets(chance(&s)), &oracle.draws(1));
    call(&mut s, &mut oracle, &[RIOLU]);
    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Prizes { player: 0, count: 5 });
    assert_agree(&engine_sets(chance(&s)), &oracle.prizes());
}

#[test]
fn with_nothing_shuffled_back_the_draws_and_the_first_search_agree_with_brute_force() {
    let hand = [MAKUHITA, POFFIN, RIOLU, FIGHTING, FIGHTING, FIGHTING, FIGHTING];
    let prizes = [
        MAKUHITA,
        RIOLU,
        LILLIES_DETERMINATION,
        LILLIES_DETERMINATION,
        POFFIN,
        FIGHTING,
    ];
    let s = your_turn_1_going_second(deck(), &hand, 0, &prizes, FIGHTING);
    let mut s = as_you_saw_it(&s, 0);
    let mut oracle = Oracle::deal(&hand);
    oracle.leaves_hand(MAKUHITA);
    oracle.draw(&[FIGHTING]);

    s.submit(Command::EndTurn).unwrap();
    assert_agree(&engine_sets(chance(&s)), &oracle.draws(1));
    call(&mut s, &mut oracle, &[RIOLU]);

    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Prizes { player: 0, count: 6 });
    assert_agree(&engine_sets(chance(&s)), &oracle.prizes());
}

const BUDEW: &str = "PRE-4";

#[test]
fn one_makuhita_seen_going_back_and_one_drawn_leaves_the_other_prized_6_in_88() {
    // The spec's example: one Makuhita you saw shuffled back by Lillie's Determination, one
    // you never saw, 47 cards Not seen yet besides it, 6 prizes; then you draw a Makuhita. The
    // other is prized only if the one drawn was the one you shuffled back: before the draw
    // it's prized 6 in 47, the draw is then 1 Makuhita of the deck's 42 cards against 2, so
    // 6 × 1 / (6 × 1 + 41 × 2) = 6/88. A 63-card deck, so that after Lillie's 8 cards the
    // Not seen yet count is 47.
    let deck: Contents = [
        (MAKUHITA, 2),
        (RIOLU, 4),
        (BUDEW, 1),
        (LILLIES_DETERMINATION, 1),
        (POFFIN, 4),
        (FIGHTING, 51),
    ]
    .iter()
    .map(|(p, n)| (p.to_string(), *n))
    .collect();
    let hand = [RIOLU, RIOLU, RIOLU, RIOLU, FIGHTING, MAKUHITA, BUDEW];
    let s = your_turn_1_going_second(deck, &hand, 3, &[FIGHTING; 6], LILLIES_DETERMINATION);
    let mut s = as_you_saw_it(&s, 0);
    // Energy and Budew into play, so only Makuhita goes back with Lillie's.
    let active = s.state().players[0].active.as_ref().unwrap().stack[0];
    let energy = in_hand(&s, FIGHTING)[0];
    s.submit(Command::AttachEnergy {
        card: energy,
        onto: active,
    })
    .unwrap();
    let budew = in_hand(&s, BUDEW)[0];
    s.submit(Command::PlayBasic { card: budew }).unwrap();
    let lillie = in_hand(&s, LILLIES_DETERMINATION)[0];
    s.submit(Command::PlayCard { card: lillie }).unwrap();
    let mut drawn = vec![POFFIN];
    drawn.extend([FIGHTING; 7]);
    s.call(Outcome::Cards(prints(&drawn))).unwrap();
    next_turn(&mut s, MAKUHITA);

    let poffin = in_hand(&s, POFFIN)[0];
    s.submit(Command::PlayCard { card: poffin }).unwrap();
    assert_eq!(chance(&s).kind, ChanceKind::Prizes { player: 0, count: 6 });
    let prized: f64 = engine_sets(chance(&s))
        .iter()
        .filter(|(set, _)| set.iter().any(|p| p == MAKUHITA))
        .map(|(_, p)| p)
        .sum();
    assert!((prized - 6.0 / 88.0).abs() < 1e-12, "{prized}");
}
