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
//! (the plan counts every outcome), nor at a sampled step. The player's draws are below
//! ("Draws").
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
//!
//! **Draws** (slice 2): the player's draws in the horizon's turn, not the opening hand, with
//! the same exceptions, valued by **line reuse** (`GLOSSARY.md`). Outcomes differ in the hand
//! too, and drawn cards are new instances whose ids follow the outcome's order, so the
//! argument above doesn't carry over; nor did a key help much (outs count what a card in the
//! prizes or being played could do, so groups came out of one or two outcomes). Instead each
//! outcome is checked itself, against the sure lines found so far at this step:
//! - **A reused line is worth 1** (`reuses`). A sure line (as above: the player's commands
//!   and picks only, no chance step, no choice of the opponent's, to a position where the
//!   goal holds) found at an earlier outcome is tried in this one, step by step, through the
//!   engine's own checks: each command among the outcome's legal commands, each answer
//!   allowed. If every step goes through in the horizon's turn and the goal holds at the end,
//!   the line is one of this outcome's lines, so the outcome is worth 1 (at most 1, and the
//!   search takes the best line; a line with no chance step sums nothing, so exactly 1). The
//!   outcome is called with its cards ordered as the line's outcome where their prints match,
//!   so the cards the line names have the same ids. A draw's order only decides which id each
//!   card gets, and ids are labels, so the outcome is worth the same in any order.
//! - **Quick rejection** (`Reused::fits`, speed only): a line that plays a drawn card is
//!   skipped without calling the outcome when the outcome drew fewer of that card's print;
//!   the card wouldn't be there to play. Skipping a line only leaves the outcome to the
//!   search, so it can't change a value.
//! - Otherwise the outcome is searched as before, and if it is worth 1, its sure line joins
//!   the ones to try (the most recently reused first, at most `REUSED_LINES`).

use std::collections::HashMap;

use crate::card_data::{Card, Kind};
use crate::engine::{Chance, ChanceKind, Choice, Command, Outcome, Pause, Pick, Session};
use crate::game::Print;

use super::outs::outs_at;
use super::reach::names;
use super::{Est, Goal, Search, SolveError, Sum, line};

/// The most sure lines a draw keeps for line reuse (`by_line_reuse`).
const REUSED_LINES: usize = 16;

/// A sure line kept for line reuse: the outcome it was found at, its steps, and the prints of
/// the drawn cards its commands play (`fits`).
struct Reused {
    first: Outcome,
    line: Vec<Step>,
    plays: Vec<Print>,
}

impl Reused {
    /// Whether the outcome drew at least the drawn cards the line plays.
    fn fits(&self, outcome: &Outcome) -> bool {
        let Outcome::Cards(drawn) = outcome else {
            return true;
        };
        let mut left: Vec<&Print> = drawn.iter().collect();
        self.plays
            .iter()
            .all(|print| match left.iter().position(|p| *p == print) {
                Some(i) => {
                    left.swap_remove(i);
                    true
                }
                None => false,
            })
    }
}

/// A step of a sure line: the player's command, or their answer to a choice.
pub(super) enum Step {
    Command(Command),
    Picks { choice: Choice, picks: Vec<Pick> },
}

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
        let outs = outs_at(
            self.cards,
            self.goal,
            s.state(),
            self.player,
            decklist,
            self.speed_ups.ability_copies,
        );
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
            let sure = if many && est.odds == 1.0 && !est.sampled {
                self.sure_line(&next)?
            } else {
                None
            };
            if sure.is_some_and(|line| sure_line_is_the_groups(&line, &group.left)) {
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

    /// Whether a draw is valued by line reuse (`by_line_reuse`): the player's, in the
    /// horizon's turn, not the opening hand.
    pub(super) fn draw_by_line_reuse(&self, s: &Session, chance: &Chance) -> bool {
        matches!(chance.kind, ChanceKind::Cards { player, .. } if player == self.player)
            && self.speed_ups.capped_groups
            && !self.splitting()
            && s.state().turn == self.last_turn
            && !self.opening_hand(s, chance)
    }

    /// A draw's value, each outcome worth 1 when a sure line found at an earlier one is reused
    /// in it, else searched ("Draws", above). Summed outcome by outcome in their order, as
    /// without, so the sum is the same to the last bit.
    pub(super) fn by_line_reuse(
        &self,
        s: &Session,
        outcomes: Vec<(Outcome, f64, u32)>,
    ) -> Result<Est, SolveError> {
        let mut sum = Sum::default();
        self.add_by_line_reuse(s, outcomes, &mut sum)?;
        Ok(sum.exact())
    }

    /// `by_line_reuse`'s outcomes, each added to `sum` with its chance.
    pub(super) fn add_by_line_reuse(
        &self,
        s: &Session,
        outcomes: Vec<(Outcome, f64, u32)>,
        sum: &mut Sum,
    ) -> Result<(), SolveError> {
        let mut lines: Vec<Reused> = Vec::new();
        for (outcome, p, _) in outcomes {
            let reused = lines.iter().position(|kept| {
                if !kept.fits(&outcome) {
                    return false;
                }
                let mut next = s.clone();
                next.call(aligned(&outcome, &kept.first))
                    .expect("a possible outcome");
                self.reuses(&next, &kept.line)
            });
            if let Some(i) = reused {
                let line = lines.remove(i);
                lines.insert(0, line);
                sum.add(p, Est::exact(1.0));
                continue;
            }
            let mut next = s.clone();
            next.call(outcome.clone()).expect("a possible outcome");
            let est = self.deeper(
                || line::Move::Chance {
                    outcome: outcome.clone(),
                },
                || self.estimate(&next, &[]),
            )?;
            if est.odds == 1.0
                && !est.sampled
                && let Some(line) = self.sure_line(&next)?
            {
                let plays = drawn_plays(s, &next, &line);
                lines.truncate(REUSED_LINES - 1);
                lines.insert(
                    0,
                    Reused {
                        first: outcome,
                        line,
                        plays,
                    },
                );
            }
            sum.add(p, est);
        }
        Ok(())
    }

    /// The sure line from `s` (worth 1 there): the best command, then the best picks, down to
    /// a position where the goal holds. `None` when it passes a chance step, a choice of the
    /// opponent's or the turn's end, or a step isn't worth exactly 1.
    pub(super) fn sure_line(&self, s: &Session) -> Result<Option<Vec<Step>>, SolveError> {
        let mut s = s.clone();
        let mut asleep: Vec<Command> = Vec::new();
        let mut line = Vec::new();
        loop {
            if s.state().turn != self.last_turn {
                return Ok(None);
            }
            match s.pause().clone() {
                Pause::Commands(player) if player == self.player => {
                    if self.holds(&s) {
                        return Ok(Some(line));
                    }
                    let (best, chosen) = self.best_command(&s, &asleep, None)?;
                    let Some(chosen) = chosen.filter(|_| best.odds == 1.0 && !best.sampled) else {
                        return Ok(None);
                    };
                    line.push(Step::Command(chosen.command));
                    s = chosen.next;
                    asleep = chosen.asleep;
                }
                Pause::Choice(choice) if choice.player == self.player => {
                    let (best, picked) = self.best_picks(&s, &choice)?;
                    let Some((picks, next)) = picked.filter(|_| best.odds == 1.0 && !best.sampled) else {
                        return Ok(None);
                    };
                    line.push(Step::Picks { choice, picks });
                    asleep.clear();
                    s = next;
                }
                _ => return Ok(None),
            }
        }
    }

    /// Whether a sure line goes through in `s` by the engine's own checks, in the horizon's
    /// turn, to a position where the goal holds (line reuse).
    fn reuses(&self, s: &Session, line: &[Step]) -> bool {
        let mut s = s.clone();
        for step in line {
            if s.state().turn != self.last_turn {
                return false;
            }
            let done = match (s.pause().clone(), step) {
                (Pause::Commands(player), Step::Command(command)) if player == self.player => {
                    let legal = s
                        .legal_commands()
                        .into_iter()
                        .any(|(c, verdict)| c == *command && verdict.is_ok());
                    legal && s.submit(command.clone()).is_ok()
                }
                (Pause::Choice(choice), Step::Picks { picks, .. }) if choice.player == self.player => {
                    s.answer(picks).is_ok()
                }
                _ => false,
            };
            if !done {
                return false;
            }
        }
        s.state().turn == self.last_turn
            && matches!(s.pause(), Pause::Commands(player) if *player == self.player)
            && self.holds(&s)
    }
}

/// Whether a `Prizes` group's sure line reads only grouped cards (above), so it reaches the
/// goal in every member of the group (`left`: what each has in the deck).
fn sure_line_is_the_groups(line: &[Step], left: &[(Print, u32)]) -> bool {
    let mut taken: Vec<(Print, u32)> = Vec::new();
    for step in line {
        let Step::Picks { choice, picks } = step else {
            continue;
        };
        let from_deck = choice
            .options
            .iter()
            .chain(picks)
            .any(|pick| matches!(pick, Pick::Print(_)));
        if !from_deck {
            continue;
        }
        if choice.min != 0 || picks.is_empty() {
            return false;
        }
        for pick in picks {
            let Pick::Print(print) = pick else {
                return false;
            };
            let Some((_, most)) = left.iter().find(|(p, _)| p == print) else {
                return false;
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
                return false;
            }
        }
    }
    true
}

/// The prints of the cards a line's commands play that the draw brought (in the hand at
/// `drawn`, just after it, and not at `before`, the draw's chance step).
fn drawn_plays(before: &Session, drawn: &Session, line: &[Step]) -> Vec<Print> {
    let player = match before.pause() {
        Pause::Chance(chance) => match chance.kind {
            ChanceKind::Cards { player, .. } => player,
            _ => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let old = &before.state().players[player as usize].hand;
    let new = &drawn.state().players[player as usize].hand;
    line.iter()
        .filter_map(|step| match step {
            Step::Command(
                Command::PlayCard { card }
                | Command::PlayBasic { card }
                | Command::AttachEnergy { card, .. }
                | Command::Evolve { card, .. },
            ) => Some(*card),
            _ => None,
        })
        .filter(|card| new.contains(card) && !old.contains(card))
        .filter_map(|card| drawn.state().print_of(card).map(str::to_string))
        .collect()
}

/// A draw's outcome with its cards ordered as `first` where their prints match (so those
/// cards get the same ids), the rest in the other places in their own order.
fn aligned(outcome: &Outcome, first: &Outcome) -> Outcome {
    let (Outcome::Cards(cards), Outcome::Cards(first)) = (outcome, first) else {
        return outcome.clone();
    };
    let mut left: Vec<Option<&Print>> = cards.iter().map(Some).collect();
    let slots: Vec<Option<Print>> = first
        .iter()
        .map(|print| left.iter_mut().find(|p| **p == Some(print))?.take().cloned())
        .collect();
    let mut rest = left.into_iter().flatten();
    let ordered = slots
        .into_iter()
        .map(|slot| slot.or_else(|| rest.next().cloned()).expect("as many cards"))
        .collect();
    Outcome::Cards(ordered)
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
