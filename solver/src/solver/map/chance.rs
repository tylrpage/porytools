//! A chance step on a line (ADR 0010, "The engine is asked"; `docs/solver.md`, "The map of
//! ways", "Draw groups"): the player's own draw, the `Prizes` chance of their first deck
//! search, or a coin flip, valued exactly over the outcomes the map tells apart. The **draw
//! groups are keyed by the lookup**: a print's key is the pieces it meets and the ways it is,
//! leaving out the ways dead for the turn (and the pieces only they need); prints with one key
//! are counted together, and prints with an empty key together as "other cards". A print the map
//! may put into play or onto a Pokémon is kept apart by print: the engine judges a card in
//! play by its own text. An outcome per count of each class, its chance the closed form
//! (hypergeometric), or summed from the engine's outcomes when the deck's split is weighed.

use crate::engine::{Chance, ChanceKind, Outcome, Session};
use crate::game::{Player, Print};
use crate::solver::facts::Spot;

use super::graph::{Map, Piece};

/// What the lookup says of a print at a position, for the draw groups: the pieces it meets
/// and the ways it is, of the ways not dead for the turn (and the pieces they need, and the
/// goal); and the print itself when the map may put it into play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub(crate) meets: Vec<usize>,
    pub(crate) is: Vec<usize>,
    pub(crate) apart: Option<Print>,
}

/// Per way of the map, whether it is live at the position: it serves the goal, or a piece a
/// live way needs, and isn't dead for the turn (ADR 0010: only a way dead for the turn stops
/// its cards being kept apart).
pub(crate) fn live_ways(map: &Map, s: &Session, player: Player) -> Vec<bool> {
    let mut live = vec![false; map.ways.len()];
    let mut seen = vec![false; map.pieces.len()];
    let mut stack = vec![map.root];
    seen[map.root] = true;
    while let Some(piece) = stack.pop() {
        for &w in &map.ways_to[piece] {
            if live[w] || map.dead_for_the_turn(w, s, player) {
                continue;
            }
            live[w] = true;
            for &n in &map.ways[w].needs {
                if !seen[n] {
                    seen[n] = true;
                    stack.push(n);
                }
            }
        }
    }
    live
}

/// A print's lookup key, with `live` the ways not dead for the turn (`live_ways`); `None`: the
/// map doesn't know it, or only by ways dead for the turn.
pub(crate) fn key(map: &Map, live: &[bool], print: &str) -> Option<Key> {
    let looked = map.lookup.get(print)?;
    let live_piece = |p: usize| {
        p == map.root
            || map
                .ways
                .iter()
                .enumerate()
                .any(|(w, way)| live[w] && way.needs.contains(&p))
    };
    let meets: Vec<usize> = looked.meets.iter().copied().filter(|&p| live_piece(p)).collect();
    let is: Vec<usize> = looked.is.iter().copied().filter(|&w| live[w]).collect();
    if meets.is_empty() && is.is_empty() {
        return None;
    }
    let into_play = |to: Spot| !matches!(to, Spot::Hand | Spot::Discard | Spot::Deck);
    let put_into_play = meets.iter().any(|&p| {
        matches!(map.pieces[p], Piece::Pokemon { .. } | Piece::Attached { .. })
            || map
                .ways
                .iter()
                .enumerate()
                .any(|(w, way)| live[w] && way.moved == Some(p) && into_play(way.to))
    });
    Some(Key {
        meets,
        is,
        apart: put_into_play.then(|| print.to_string()),
    })
}

/// The chance's outcomes the map tells apart, each with its chance; none for a chance the map
/// doesn't value (another player's cards, prizes taken).
pub(crate) fn outcomes(
    map: &Map,
    s: &Session,
    chance: &Chance,
    player: Player,
) -> Option<Vec<(Outcome, f64)>> {
    let count = match chance.kind {
        ChanceKind::CoinFlip => return Some(chance.outcomes()),
        ChanceKind::Cards { player: p, count } | ChanceKind::Prizes { player: p, count } if p == player => {
            count
        }
        _ => return None,
    };
    // The classes: one per key, in pool order, then the other cards together (last).
    let mut keys: Vec<Key> = Vec::new();
    let mut classes: Vec<Vec<(Print, u32)>> = Vec::new();
    let mut other: Vec<(Print, u32)> = Vec::new();
    let live = live_ways(map, s, player);
    for (print, n) in &chance.pool {
        match key(map, &live, print) {
            Some(k) => match keys.iter().position(|x| *x == k) {
                Some(i) => classes[i].push((print.clone(), *n)),
                None => {
                    keys.push(k);
                    classes.push(vec![(print.clone(), *n)]);
                }
            },
            None => other.push((print.clone(), *n)),
        }
    }
    classes.push(other);
    let class_of = |print: &str| {
        classes
            .iter()
            .position(|c| c.iter().any(|(p, _)| p == print))
            .expect("a pool print has a class")
    };
    let mut out: Vec<(Vec<u32>, Outcome, f64)> = Vec::new();
    if chance.unknown.is_none() {
        // Every set of the pool equally likely: each count of each class, hypergeometric.
        let sizes: Vec<u32> = classes.iter().map(|c| c.iter().map(|(_, n)| n).sum()).collect();
        let all = choose(sizes.iter().sum(), count);
        for counts in splits(&sizes, count) {
            let ways: f64 = sizes.iter().zip(&counts).map(|(&n, &k)| choose(n, k)).product();
            let prints = representative(&classes, &counts);
            out.push((counts, Outcome::Cards(prints), ways / all));
        }
    } else {
        // Splits weighed by what the player knows of the deck: the engine's outcomes, summed
        // per count of each class.
        for (outcome, p) in chance.outcomes() {
            let Outcome::Cards(prints) = &outcome else {
                return None;
            };
            let mut counts = vec![0; classes.len()];
            for print in prints {
                counts[class_of(print)] += 1;
            }
            match out.iter_mut().find(|(c, _, _)| *c == counts) {
                Some(entry) => entry.2 += p,
                None => out.push((counts, outcome, p)),
            }
        }
    }
    Some(
        out.into_iter()
            .filter(|(_, _, p)| *p > 0.0)
            .map(|(_, o, p)| (o, p))
            .collect(),
    )
}

/// Every way to split `count` cards over classes of these sizes.
fn splits(sizes: &[u32], count: u32) -> Vec<Vec<u32>> {
    let Some((&last, rest)) = sizes.split_last() else {
        return if count == 0 { vec![Vec::new()] } else { Vec::new() };
    };
    let mut out = Vec::new();
    for k in 0..=last.min(count) {
        for mut split in splits(rest, count - k) {
            split.push(k);
            out.push(split);
        }
    }
    out
}

/// One outcome with these counts of each class: a class's prints in pool order.
fn representative(classes: &[Vec<(Print, u32)>], counts: &[u32]) -> Vec<Print> {
    let mut prints = Vec::new();
    for (class, &k) in classes.iter().zip(counts) {
        let mut left = k;
        for (print, n) in class {
            let take = left.min(*n);
            prints.extend(std::iter::repeat_n(print.clone(), take as usize));
            left -= take;
        }
    }
    prints
}

fn choose(n: u32, k: u32) -> f64 {
    if k > n {
        return 0.0;
    }
    (0..k).fold(1.0, |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::testing::{DRAW_4_SUPPORTER, cards, in_hand, your_turn_1_going_second};
    use crate::engine::Command;
    use crate::game::record::Contents;
    use crate::solver::CardGroup;
    use crate::solver::map::graph::{At, Group};

    const MAKUHITA: &str = "MEG-72";
    const RIOLU: &str = "MEG-76";
    const HARIYAMA: &str = "MEG-73";
    const FIGHTING: &str = "MEE-14";
    const SWITCH: &str = "MEG-130";

    /// Going second at your first turn: Makuhita Active (Retreat Cost 2, no Energy), Riolu
    /// Benched; Switch, Draw 4 Supporter and Fighting Energy in the hand, Hariyama besides.
    fn board() -> Session<'static> {
        let deck: Contents = vec![
            (MAKUHITA.into(), 1),
            (RIOLU.into(), 1),
            (SWITCH.into(), 1),
            (DRAW_4_SUPPORTER.into(), 1),
            (FIGHTING.into(), 4),
            (HARIYAMA.into(), 52),
        ];
        let hand = [
            MAKUHITA,
            RIOLU,
            SWITCH,
            DRAW_4_SUPPORTER,
            FIGHTING,
            HARIYAMA,
            HARIYAMA,
        ];
        your_turn_1_going_second(deck, &hand, 1, &[HARIYAMA; 6], HARIYAMA)
    }

    fn prints() -> Vec<Print> {
        [MAKUHITA, RIOLU, SWITCH, DRAW_4_SUPPORTER, FIGHTING, HARIYAMA]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn prints_that_meet_the_same_pieces_are_one_draw_group() {
        // The goal "Riolu or Makuhita in the hand": both meet only it (and the deck piece the
        // draw reads), are the source of no way, and no way puts them into play: one key.
        let goal = Piece::InHand(Group::of(&CardGroup {
            names: vec!["Riolu".into(), "Makuhita".into()],
            prints: Vec::new(),
        }));
        let map = Map::build(cards(), &prints(), goal);
        let s = board();
        let live = live_ways(&map, &s, 0);
        let riolu = key(&map, &live, RIOLU).unwrap();
        assert_eq!(key(&map, &live, MAKUHITA), Some(riolu.clone()));
        assert_eq!(riolu.apart, None);
        // Draw 4 Supporter is a way of its own: a class of its own. Switch meets nothing here.
        assert_ne!(key(&map, &live, DRAW_4_SUPPORTER), Some(riolu));
        assert_eq!(key(&map, &live, SWITCH), None);
    }

    #[test]
    fn a_way_dead_for_the_turn_stops_its_cards_being_kept_apart() {
        // "Riolu in the Active Spot": Fighting Energy is a way to the Retreat Cost paid by the
        // turn's attachment, so it is kept apart (by print: the engine judges it in play).
        let goal = Piece::Pokemon {
            cards: Group::of(&CardGroup {
                names: vec!["Riolu".into()],
                prints: Vec::new(),
            }),
            at: At::Active,
        };
        let map = Map::build(cards(), &prints(), goal);
        let mut s = board();
        let live = live_ways(&map, &s, 0);
        let energy = key(&map, &live, FIGHTING).unwrap();
        assert_eq!(energy.apart.as_deref(), Some(FIGHTING));
        assert!(key(&map, &live, SWITCH).is_some());
        // The attachment made: every way that needs it is dead for the turn, so a Fighting
        // Energy drawn is counted with the other cards.
        let card = in_hand(&s, FIGHTING)[0];
        let onto = s.state().players[0].active.as_ref().unwrap().stack[0];
        s.submit(Command::AttachEnergy { card, onto }).unwrap();
        let live = live_ways(&map, &s, 0);
        assert_eq!(key(&map, &live, FIGHTING), None);
        assert!(key(&map, &live, SWITCH).is_some());
    }

    #[test]
    fn splits_cover_every_count_within_each_class() {
        assert_eq!(
            splits(&[1, 3], 2),
            [vec![2, 0], vec![1, 1], vec![0, 2]]
                .into_iter()
                .filter(|s| s[0] <= 1)
                .collect::<Vec<_>>()
        );
        let total: f64 = splits(&[1, 2, 5], 3)
            .iter()
            .map(|s| choose(1, s[0]) * choose(2, s[1]) * choose(5, s[2]))
            .sum();
        assert_eq!(total, choose(8, 3));
    }
}
