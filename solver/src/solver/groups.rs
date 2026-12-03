//! Capped chance groups (M6 23, `docs/solver.md`, "Capped chance groups"): a chance step's
//! outcomes grouped by the counts the goal and its outs can tell apart, capped, one
//! representative searched per group, its value taken for the whole group only when it
//! provably is every member's. Otherwise the group splits back into its members, searched as
//! before.
//!
//! **Which chance steps.** For now the player's `Prizes` chance in the horizon's turn (their
//! first look at their deck): its outcomes differ only by which of the unseen cards are the
//! face-down prizes, so the members of a group differ only by which cards are left in the
//! deck. Their hands, discard piles and Pokémon in play are the same. Not while splitting
//! (the plan counts every outcome), nor at a sampled step.
//!
//! **The key.** For each tracked print, how many copies are left in the deck, capped: a print
//! the goal's ceiling counts (`ceiling_cap`) at the goal's highest count, an out or a card an
//! out needs (`outs.rs`) at 1. Untracked prints aren't in the key. With classes (alike or inert
//! cards), only when each tracked print is a class of its own, since an outcome then counts
//! its class, not its print. Each group's chance is the sum of its members' chances.
//!
//! **Why the ceiling at the representative is the group's.** After the `Prizes` chance the
//! player knows their prizes, and the ceiling (`ceiling.rs`) is 0 or 1. Only its part that
//! reads where the goal's cards are (`only_prizes`): the representative is in the middle of
//! the searching card's effect, where the card being played is in no zone the reach check
//! reads, and leaving that check out only makes the ceiling looser, still above every line.
//! That part is, for each of the goal's atoms, whether the copies outside the prizes, less
//! what the position fixes (the same in every member), reach a count no higher than the
//! goal's highest count. For each atom that is
//! "the copies of its prints left in the deck reach some n ≤ cap", and a sum of counts each
//! capped at the cap reaches n exactly when the sum of the counts does. So every member has
//! the representative's ceiling, and a ceiling of 0 there makes the whole group worth 0.
//!
//! **Why a sure line that reads only grouped cards is the group's.** The representative is
//! worth 1 through a line (`sure_line_is_the_groups`): the best command, then the best
//! picks, down to a position where the goal holds. Accepted only when the line
//! - has no chance step and no choice of the opponent's: each step is the player's command
//!   or picks, so the same steps can be taken in a member;
//! - takes from the deck (picks by print) only tracked prints, no more of each over the line
//!   than the group's capped count left in the deck (so every member has them), never an
//!   empty set of them, and only from choices whose least number of picks is 0.
//!
//! In a member, the same commands are legal: legality reads the hand, the cards in play,
//! the discard pile and this turn's history, the same in every member (cards taken from the
//! deck are the same prints, so the same up to which copy). A choice that takes from the deck
//! offers the cards that pass its filter: in a member at least the picked ones (it has them),
//! so the choice appears (at least one to find), its most is at least the picks (the effect's
//! own most and the room are the same), and its least is 0 as the representative's (a least
//! is only lowered to the most when fewer are found, so a least of 0 there is the effect's
//! own). Every other choice offers cards outside the deck, the same in every member. Picks
//! move the same prints to the same places, so after each step the members still differ only
//! by which untracked cards are in the deck, and the deck is read again only by a later
//! search (the same check, counted over the whole line) or a draw (not in an accepted line).
//! At the end the goal reads the hand and play, the same in every member: it holds there
//! too. A member is worth at most 1, and this line gets it 1.

use std::collections::HashMap;

use crate::card_data::{Card, Kind};
use crate::engine::{Chance, ChanceKind, Command, Outcome, Pause, Pick, Session};
use crate::game::Print;

use super::outs::outs_at;
use super::reach::names;
use super::{Est, Goal, Search, SolveError, Sum, line};

/// A group of a chance's outcomes: their indexes (the first is the representative), and for
/// each tracked print, how many are left in the deck in every member (capped).
pub(super) struct Group {
    members: Vec<usize>,
    left: Vec<(Print, u32)>,
}

impl Search<'_> {
    /// The groups of a chance step's outcomes, when capped groups apply to it.
    pub(super) fn groups(
        &self,
        s: &Session,
        chance: &Chance,
        outcomes: &[(Outcome, f64, u32)],
    ) -> Option<Vec<Group>> {
        let ChanceKind::Prizes { player, .. } = chance.kind else {
            return None;
        };
        if !self.speed_ups.capped_groups
            || player != self.player
            || self.splitting()
            || s.state().turn != self.last_turn
        {
            return None;
        }
        let tracked = self.tracked(s, chance)?;
        let mut index: HashMap<Vec<u32>, usize> = HashMap::new();
        let mut groups: Vec<Group> = Vec::new();
        for (i, (outcome, _, _)) in outcomes.iter().enumerate() {
            let Outcome::Cards(prized) = outcome else {
                return None;
            };
            let key: Vec<u32> = tracked
                .iter()
                .map(|(print, n, cap)| {
                    let taken = prized.iter().filter(|p| *p == print).count() as u32;
                    n.saturating_sub(taken).min(*cap)
                })
                .collect();
            match index.get(&key) {
                Some(&g) => groups[g].members.push(i),
                None => {
                    index.insert(key.clone(), groups.len());
                    let left = tracked
                        .iter()
                        .zip(key)
                        .map(|((print, _, _), n)| (print.clone(), n))
                        .collect();
                    groups.push(Group {
                        members: vec![i],
                        left,
                    });
                }
            }
        }
        Some(groups)
    }

    /// The tracked prints of the chance's pool, with their copies in it and their caps: the
    /// prints the ceiling counts, the outs and the cards they need. `None` when a tracked
    /// print shares a class with another print of the pool.
    fn tracked(&self, s: &Session, chance: &Chance) -> Option<Vec<(Print, u32, u32)>> {
        let decklist = s.record().start.players[self.player as usize]
            .deck
            .contents
            .as_ref();
        let outs = outs_at(self.cards, self.goal, s.state(), self.player, decklist);
        let mode = self.class_mode(s, chance);
        let pool: Vec<&(Print, u32)> = chance.pool.iter().filter(|(_, n)| *n > 0).collect();
        let mut tracked = Vec::new();
        for (print, n) in &pool {
            let card = self.cards.of_print(print)?;
            let out = outs.outs.iter().any(|o| o.print == *print) || outs.needed.contains(print);
            let cap = match ceiling_cap(self.goal, print, card) {
                Some(cap) => cap,
                None if out => 1,
                None => continue,
            };
            if let Some(mode) = mode {
                let class = self.keys.print_class(print, mode);
                if pool
                    .iter()
                    .any(|(p, _)| p != print && self.keys.print_class(p, mode) == class)
                {
                    return None;
                }
            }
            tracked.push((print.clone(), *n, cap));
        }
        Some(tracked)
    }

    /// A chance step's value by groups: one representative each, its value the group's when
    /// it provably is (above), else each member searched. Summed outcome by outcome in their
    /// order, as without groups, so the sum is the same to the last bit (a member's own value
    /// would be exactly the group's 0 or 1).
    pub(super) fn grouped(
        &self,
        s: &Session,
        outcomes: Vec<(Outcome, f64, u32)>,
        groups: Vec<Group>,
    ) -> Result<Est, SolveError> {
        let mut values: Vec<Option<Est>> = vec![None; outcomes.len()];
        for group in groups {
            let first = &outcomes[group.members[0]].0;
            let mut next = s.clone();
            next.call(first.clone()).expect("a possible outcome");
            let many = group.members.len() > 1;
            let prizes_known = next.state().players[self.player as usize].deck.contents.is_some();
            if many && prizes_known && self.ceiling_of(&next, true) == Some(0.0) {
                for &i in &group.members {
                    values[i] = Some(Est::exact(0.0));
                }
                continue;
            }
            let est = self.deeper(
                || line::Move::Chance {
                    outcome: first.clone(),
                },
                || self.estimate(&next, &[]),
            )?;
            values[group.members[0]] = Some(est);
            if many && est.odds == 1.0 && !est.sampled && self.sure_line_is_the_groups(&next, &group.left)? {
                for &i in &group.members[1..] {
                    values[i] = Some(est);
                }
                continue;
            }
            for &i in &group.members[1..] {
                let outcome = &outcomes[i].0;
                let mut next = s.clone();
                next.call(outcome.clone()).expect("a possible outcome");
                let est = self.deeper(
                    || line::Move::Chance {
                        outcome: outcome.clone(),
                    },
                    || self.estimate(&next, &[]),
                )?;
                values[i] = Some(est);
            }
        }
        let mut sum = Sum::default();
        for ((_, p, _), est) in outcomes.iter().zip(values) {
            sum.add(*p, est.expect("every outcome valued"));
        }
        Ok(sum.exact())
    }

    /// Whether the representative's sure line (worth 1 from `s`) reads only grouped cards, so
    /// it reaches the goal in every member of the group (`left`: what each has in the deck).
    fn sure_line_is_the_groups(&self, s: &Session, left: &[(Print, u32)]) -> Result<bool, SolveError> {
        let mut s = s.clone();
        let mut asleep: Vec<Command> = Vec::new();
        let mut taken: Vec<(Print, u32)> = Vec::new();
        loop {
            if s.state().turn != self.last_turn {
                return Ok(false);
            }
            match s.pause().clone() {
                Pause::Commands(player) if player == self.player => {
                    if self.holds(&s) {
                        return Ok(true);
                    }
                    let (best, chosen) = self.best_command(&s, &asleep, None)?;
                    let Some(chosen) = chosen.filter(|_| best.odds == 1.0 && !best.sampled) else {
                        return Ok(false);
                    };
                    s = chosen.next;
                    asleep = chosen.asleep;
                }
                Pause::Choice(choice) if choice.player == self.player => {
                    let (best, picked) = self.best_picks(&s, &choice)?;
                    let Some((picks, next)) = picked.filter(|_| best.odds == 1.0 && !best.sampled) else {
                        return Ok(false);
                    };
                    let from_deck: Vec<&Print> = choice
                        .options
                        .iter()
                        .chain(&picks)
                        .filter_map(|pick| match pick {
                            Pick::Print(print) => Some(print),
                            _ => None,
                        })
                        .collect();
                    if !from_deck.is_empty() {
                        if choice.min != 0 || picks.is_empty() {
                            return Ok(false);
                        }
                        for pick in &picks {
                            let Pick::Print(print) = pick else {
                                return Ok(false);
                            };
                            let Some((_, most)) = left.iter().find(|(p, _)| p == print) else {
                                return Ok(false);
                            };
                            let n = match taken.iter_mut().find(|(p, _)| p == print) {
                                Some((_, n)) => n,
                                None => {
                                    taken.push((print.clone(), 0));
                                    &mut taken.last_mut().expect("just pushed").1
                                }
                            };
                            *n += 1;
                            if *n > *most {
                                return Ok(false);
                            }
                        }
                    }
                    asleep.clear();
                    s = next;
                }
                _ => return Ok(false),
            }
        }
    }
}

/// The most copies of a print the goal's ceiling can count, when it counts the print at all:
/// a part's highest count, unbounded where the ceiling counts Energy against an attack's cost
/// or an attachment.
fn ceiling_cap(goal: &Goal, print: &str, card: &Card) -> Option<u32> {
    #[allow(unreachable_patterns)]
    match goal {
        Goal::InHand { cards, at_least } | Goal::InPlay { cards, at_least, .. } => {
            names(cards, print, card).then_some(*at_least)
        }
        Goal::CanAttack { pokemon, .. } | Goal::EnergyAttached { pokemon, .. } => {
            (card.name == *pokemon || card.kind == Kind::Energy).then_some(u32::MAX)
        }
        Goal::And { parts } | Goal::Or { parts } => {
            parts.iter().filter_map(|g| ceiling_cap(g, print, card)).max()
        }
        _ => Some(u32::MAX),
    }
}
