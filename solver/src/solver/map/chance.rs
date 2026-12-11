//! A chance step on a line (ADR 0010, "The engine is asked"; `docs/solver.md`, "The map of
//! ways"): the player's own draw, the `Prizes` chance of their first deck search, or a coin
//! flip, valued exactly over the outcomes the map tells apart. Each print of the pool that
//! meets a piece of the map is its own class; every other print is one class, "other cards":
//! the map's plays pick cards only by its pieces' groups, so which other card it is never
//! changes a line. An outcome per count of each class, with its chance summed.

use crate::card_data::Cards;
use crate::engine::{Chance, ChanceKind, Outcome};
use crate::game::{Player, Print};

use super::graph::Map;

/// The chance's outcomes the map tells apart, each with its chance; none for a chance the map
/// doesn't value (another player's cards, prizes taken).
pub(crate) fn outcomes(
    map: &Map,
    cards: &Cards,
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
    let meets = |print: &str| {
        map.pieces
            .iter()
            .any(|piece| piece.group().is_some_and(|g| g.passes(cards, print)))
    };
    // The classes: each print that meets a piece, then the other cards together (last).
    let mut classes: Vec<Vec<(Print, u32)>> = Vec::new();
    let mut other: Vec<(Print, u32)> = Vec::new();
    for (print, n) in &chance.pool {
        if meets(print) {
            classes.push(vec![(print.clone(), *n)]);
        } else {
            other.push((print.clone(), *n));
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
