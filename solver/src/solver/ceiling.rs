//! The ceiling (M6 28, `docs/solver.md`, "Ceiling stop"): from a position of the horizon's
//! turn, the chance that the goal can still be met at all, given where its cards may be.
//!
//! **Why it's above every line.** The only thing the player doesn't know that the goal can
//! depend on is which of the cards they haven't seen are their face-down prizes, and nothing
//! moves a Prize card before the goal is checked (it's checked before the attack, and no
//! effect takes a card from the prizes). So for each way the prizes can split, each part is
//! checked against the cards outside them: if no line could meet it with those cards, none
//! does. Each check is an over-estimate ("may still hold"), so the chance over the splits is
//! at least every line's odds. A part with no check of its own answers "may hold", so new
//! parts plug in. And and Or are checked on the same split, never multiplied: parts that
//! share cards aren't independent.
//!
//! The pool, the prize count and each split's weight are the engine's own (`OwnDeck`'s pool
//! and how many of it are prizes, weighed by `PrizeWeights` once cards the player saw went
//! back into the deck, M6 31), so the ceiling and the engine's draws agree on how likely each
//! split is. After the first deck search the prizes are known (the cards not seen less the
//! known pool), there's one split, and the ceiling is 0 or 1.

use crate::card_data::{Card, Kind};
use crate::cards;
use crate::engine::continuous::Source;
use crate::engine::{ContinuousKind, CostChange, ModifierKind, modified_cost};
use crate::game::knowledge::PrizeWeights;
use crate::game::queries::{bench_limit, energy_attached_this_turn};
use crate::game::record::Contents;
use crate::game::{Id, State};

use super::reach::{Reacher, names};
use super::{CardGroup, Goal, Place, choose};

/// Where the player's prizes may be.
pub(super) struct Prizes {
    /// The cards that may be prizes, `count` of them.
    pub pool: Contents,
    pub count: u32,
    /// How likely each split of the pool is (empty: every set of `count` cards alike).
    pub weights: PrizeWeights,
    /// Prizes the player knows, by print, besides the known prize cards in the state.
    pub known: Contents,
}

/// A set of cards the goal counts outside the prizes.
#[derive(Clone, Copy, PartialEq)]
enum Atom<'g> {
    Group(&'g CardGroup),
    /// Pokémon of this name.
    Named(&'g str),
    /// An Energy card that may provide a unit of this type, or with none, any unit
    /// (`cards::energy_may_provide`).
    Provides(Option<&'g str>),
    /// Any Energy card.
    Energy,
}

impl Atom<'_> {
    fn matches(&self, print: &str, card: &Card) -> bool {
        match self {
            Atom::Group(group) => names(group, print, card),
            Atom::Named(name) => card.kind == Kind::Pokemon && card.name == *name,
            Atom::Provides(t) => {
                let units = cards::energy_may_provide(card);
                match t {
                    Some(t) => units.iter().any(|u| u.counts_for(t)),
                    None => !units.is_empty(),
                }
            }
            Atom::Energy => card.kind == Kind::Energy,
        }
    }
}

/// What a part needs of a split, with what the position fixes already worked out.
enum Need {
    Yes,
    No,
    /// `base` cards of atom `atom` outside the prizes, less the prized ones, at least `n`.
    AtLeast {
        atom: usize,
        base: u32,
        n: u32,
    },
    All(Vec<Need>),
    Any(Vec<Need>),
}

impl Need {
    fn met(&self, prized: &[u32]) -> bool {
        match self {
            Need::Yes => true,
            Need::No => false,
            Need::AtLeast { atom, base, n } => base.saturating_sub(prized[*atom]) >= *n,
            Need::All(needs) => needs.iter().all(|need| need.met(prized)),
            Need::Any(needs) => needs.iter().any(|need| need.met(prized)),
        }
    }
}

struct Plan<'g> {
    atoms: Vec<Atom<'g>>,
}

impl<'g> Plan<'g> {
    fn atom(&mut self, atom: Atom<'g>) -> usize {
        match self.atoms.iter().position(|a| *a == atom) {
            Some(i) => i,
            None => {
                self.atoms.push(atom);
                self.atoms.len() - 1
            }
        }
    }
}

impl Reacher<'_> {
    /// The goal's ceiling at `state`, a position of the horizon's turn at the player's
    /// commands (1 when the record doesn't know their decklist). `only_prizes`: only where the
    /// goal's cards may be, not whether a card the player can still use brings one to the hand
    /// (sound anywhere in the turn, also while a card is being played and is in no zone the
    /// reach check reads; never lower than the full ceiling).
    pub(super) fn ceiling(&self, goal: &Goal, state: &State, prizes: &Prizes, only_prizes: bool) -> f64 {
        let Some(decklist) = &self.decklist else {
            return 1.0;
        };
        // Known prizes count as never in the deck.
        let mut decklist = decklist.clone();
        for (print, n) in &prizes.known {
            if let Some(entry) = decklist.iter_mut().find(|(p, _)| p == print) {
                entry.1 = entry.1.saturating_sub(*n);
            }
        }
        let mut plan = Plan { atoms: Vec::new() };
        let need = self.need(goal, state, &decklist, &mut plan, only_prizes);
        if plan.atoms.len() > 32 {
            return 1.0;
        }
        // The pool by which atoms each card is in: cards in the same ones are alike here. Each
        // class has the weight of x of it prized, for x up to the prizes: a product over its
        // prints of each print's weights (n choose k for a print not listed).
        let top = prizes.count as usize;
        let mut classes: Vec<(u32, u32, Vec<f64>)> = Vec::new();
        for (print, n) in prizes.pool.iter().filter(|(_, n)| *n > 0) {
            let Some(card) = self.cards.of_print(print) else {
                continue;
            };
            let mask = plan
                .atoms
                .iter()
                .enumerate()
                .filter(|(_, a)| a.matches(print, card))
                .fold(0u32, |m, (i, _)| m | 1 << i);
            let listed = prizes.weights.0.iter().find(|(p, _)| p == print);
            let weights: Vec<f64> = (0..=top as u32)
                .map(|k| match listed {
                    Some((_, w)) if k <= *n => w.get(k as usize).copied().unwrap_or(0.0),
                    Some(_) => 0.0,
                    None => choose(*n, k),
                })
                .collect();
            match classes.iter_mut().find(|(m, _, _)| *m == mask) {
                Some((_, size, w)) => {
                    *size += n;
                    *w = product(w, &weights);
                }
                None => classes.push((mask, *n, weights)),
            }
        }
        let total: u32 = classes.iter().map(|(_, n, _)| n).sum();
        if prizes.count > total {
            return 1.0;
        }
        let (mut met, mut all) = (0.0, 0.0);
        let mut taken = vec![0u32; classes.len()];
        let mut prized = vec![0u32; plan.atoms.len()];
        splits(
            &classes,
            0,
            prizes.count,
            1.0,
            &mut taken,
            &mut |weight, taken| {
                all += weight;
                prized.iter_mut().for_each(|p| *p = 0);
                for ((mask, _, _), &x) in classes.iter().zip(taken) {
                    for (i, p) in prized.iter_mut().enumerate() {
                        if mask & 1 << i != 0 {
                            *p += x;
                        }
                    }
                }
                if need.met(&prized) {
                    met += weight;
                }
            },
        );
        if all == 0.0 { 1.0 } else { met / all }
    }

    fn need<'g>(
        &'g self,
        goal: &'g Goal,
        state: &State,
        decklist: &Contents,
        plan: &mut Plan<'g>,
        only_prizes: bool,
    ) -> Need {
        #[allow(unreachable_patterns)]
        match goal {
            Goal::InHand { cards, at_least } => {
                let me = &state.players[self.player as usize];
                if self.count(cards, state, &me.hand) >= *at_least {
                    return Need::Yes;
                }
                if !only_prizes && !self.can_bring(cards, state) {
                    return Need::No;
                }
                let atom = Atom::Group(cards);
                Need::AtLeast {
                    atom: plan.atom(atom),
                    base: self.outside(atom, state, decklist, false),
                    n: *at_least,
                }
            }
            Goal::InPlay {
                cards,
                at_least,
                place,
            } => {
                // The Stadium counts for in play.
                let bench = bench_limit(state, self.player) as u32;
                let room = match place {
                    Place::Active => 1,
                    Place::Bench => bench,
                    Place::InPlay => 1 + bench + 1,
                };
                if *at_least > room {
                    return Need::No;
                }
                // Copies already in play count wherever they are: a looser ceiling (switching,
                // a Basic to evolve) is still above every line.
                let atom = Atom::Group(cards);
                // The opponent's Stadium in play counts too, whoever played it.
                let theirs: Vec<Id> = match place {
                    Place::InPlay => state
                        .stadium
                        .iter()
                        .copied()
                        .filter(|id| state.cards.get(id).is_some_and(|c| c.owner != self.player))
                        .collect(),
                    _ => Vec::new(),
                };
                Need::AtLeast {
                    atom: plan.atom(atom),
                    base: self.outside(atom, state, decklist, true) + self.count_atom(atom, state, &theirs),
                    n: *at_least,
                }
            }
            Goal::And { parts } => Need::All(
                parts
                    .iter()
                    .map(|g| self.need(g, state, decklist, plan, only_prizes))
                    .collect(),
            ),
            Goal::Or { parts } => Need::Any(
                parts
                    .iter()
                    .map(|g| self.need(g, state, decklist, plan, only_prizes))
                    .collect(),
            ),
            Goal::CanAttack { pokemon, attack } => {
                let cost = self.attack_cost(pokemon, attack, state, decklist);
                let Some(cost) = cost else {
                    return Need::Yes;
                };
                self.carried(pokemon, state, decklist, plan, |attached, plan| {
                    self.short_of_cost(&cost, attached, plan, state, decklist)
                })
            }
            Goal::EnergyAttached {
                pokemon,
                energy,
                at_least,
            } => {
                let atom = match energy {
                    Some(t) => Atom::Provides(Some(t.as_str())),
                    None => Atom::Energy,
                };
                // A type counts units, which a card may provide several of; Any counts cards.
                let per_card = if energy.is_some() {
                    most_units(self.cards, decklist)
                } else {
                    1
                };
                self.carried(pokemon, state, decklist, plan, |attached, plan| {
                    let have = attached
                        .iter()
                        .map(|(print, card)| match energy {
                            Some(t) => cards::energy_may_provide(card)
                                .iter()
                                .filter(|u| u.counts_for(t))
                                .count() as u32,
                            None => u32::from(atom.matches(print, card)),
                        })
                        .sum::<u32>();
                    let short = at_least.saturating_sub(have).div_ceil(per_card);
                    if short > self.energy_cap(state) {
                        return Need::No;
                    }
                    if short == 0 {
                        return Need::Yes;
                    }
                    Need::AtLeast {
                        atom: plan.atom(atom),
                        base: self.outside(atom, state, decklist, false),
                        n: short,
                    }
                })
            }
            _ => Need::Yes,
        }
    }

    /// A part met by a Pokémon named `pokemon` with Energy attached: some Pokémon carries it
    /// (a Pokémon of that name in play, or any when one may evolve into it, or a new one with nothing attached),
    /// a Pokémon of that name is in play or outside the prizes, and the carrier meets
    /// `short` (what it needs of the Energy outside the prizes, given its attached cards).
    fn carried<'g>(
        &self,
        pokemon: &'g str,
        state: &State,
        decklist: &Contents,
        plan: &mut Plan<'g>,
        mut short: impl FnMut(&[(&str, &Card)], &mut Plan<'g>) -> Need,
    ) -> Need {
        let me = &state.players[self.player as usize];
        let named = Atom::Named(pokemon);
        let in_play = me
            .active
            .iter()
            .chain(&me.bench)
            .any(|pk| self.count_atom(named, state, &pk.stack[pk.stack.len().saturating_sub(1)..]) > 0);
        let found = if in_play {
            Need::Yes
        } else {
            Need::AtLeast {
                atom: plan.atom(named),
                base: self.outside(named, state, decklist, true),
                n: 1,
            }
        };
        // Only a Pokémon of that name carries it, or one that may evolve into one.
        let evolves = decklist.iter().any(|(print, _)| {
            self.cards
                .of_print(print)
                .is_some_and(|c| named.matches(print, c) && !c.is_basic_pokemon())
        });
        let mut carriers: Vec<Vec<(&str, &Card)>> = me
            .active
            .iter()
            .chain(&me.bench)
            .filter(|pk| {
                evolves || self.count_atom(named, state, &pk.stack[pk.stack.len().saturating_sub(1)..]) > 0
            })
            .map(|pk| {
                pk.attached
                    .iter()
                    .filter_map(|&id| {
                        let print = state.print_of(id)?;
                        Some((print, self.cards.of_print(print)?))
                    })
                    .collect()
            })
            .collect();
        carriers.push(Vec::new());
        let any = carriers.iter().map(|attached| short(attached, plan)).collect();
        Need::All(vec![found, Need::Any(any)])
    }

    /// The least the attack's cost may be this turn: its printed cost (the first card of that
    /// name with the attack, in the decklist or in play) less every attack cost reduction a
    /// card of the decklist or in play declares, as if all applied (none when one declares a
    /// set), so the ceiling never falls short (`docs/engine.md`, "Cost modifiers").
    fn attack_cost(
        &self,
        pokemon: &str,
        attack: &str,
        state: &State,
        decklist: &Contents,
    ) -> Option<Vec<String>> {
        let me = &state.players[self.player as usize];
        let in_play = me
            .active
            .iter()
            .chain(&me.bench)
            .filter_map(|pk| state.print_of(*pk.stack.last()?));
        let printed = decklist
            .iter()
            .map(|(print, _)| print.as_str())
            .chain(in_play)
            .filter_map(|print| self.cards.of_print(print))
            .filter(|card| card.name == pokemon)
            .find_map(|card| card.attacks.iter().find(|a| a.name == attack))?;
        let on_board = (0..2usize)
            .flat_map(|p| {
                let pl = &state.players[p];
                pl.active.iter().chain(&pl.bench)
            })
            .flat_map(|pk| pk.stack.last().into_iter().chain(&pk.attached))
            .chain(&state.stadium)
            .filter_map(|&id| state.print_of(id));
        let mut less = Vec::new();
        for card in decklist
            .iter()
            .map(|(print, _)| print.as_str())
            .chain(on_board)
            .filter_map(|print| self.cards.of_print(print))
        {
            let Some(def) = cards::of(&card.id) else { continue };
            for m in &def.continuous {
                let ContinuousKind::Modifier(ModifierKind::AttackCost(change)) = &m.kind else {
                    continue;
                };
                if let Source::Attack(name) = m.source
                    && (card.name != pokemon || name != attack)
                {
                    continue;
                }
                match change {
                    CostChange::Set(_) => return Some(Vec::new()),
                    CostChange::Less(types) => less.extend(types.iter().copied()),
                    CostChange::More(_) => {}
                }
            }
        }
        Some(modified_cost(&printed.cost, &[&CostChange::Less(less)]))
    }

    /// What paying `cost` needs beyond the `attached` cards: the Energy cards that may provide
    /// each type it's short of and in all, outside the prizes, within the Energy cap. As the
    /// engine pays a cost (`cost_met`), with the most each card may provide
    /// (`cards::energy_may_provide`); a card that may provide several units counts as covering
    /// that many symbols, and a unit of more than one type leaves only the count in all.
    fn short_of_cost<'g>(
        &self,
        cost: &[String],
        attached: &[(&str, &Card)],
        plan: &mut Plan<'g>,
        state: &State,
        decklist: &Contents,
    ) -> Need {
        let mut provided: Vec<cards::Unit> = attached
            .iter()
            .flat_map(|(_, c)| cards::energy_may_provide(c))
            .collect();
        let per_card = most_units(self.cards, decklist);
        if provided.iter().any(|u| u.0.len() > 1) {
            let all = (cost.len() as u32)
                .saturating_sub(provided.len() as u32)
                .div_ceil(per_card);
            if all > self.energy_cap(state) {
                return Need::No;
            }
            if all == 0 {
                return Need::All(Vec::new());
            }
            let atom = Atom::Provides(None);
            return Need::AtLeast {
                atom: plan.atom(atom),
                base: self.outside(atom, state, decklist, false),
                n: all,
            };
        }
        let mut short: Vec<(&'static str, u32)> = Vec::new();
        let mut colorless = 0u32;
        for symbol in cost {
            if symbol == "Colorless" {
                colorless += 1;
            } else if let Some(i) = provided.iter().position(|u| u.counts_for(symbol)) {
                provided.swap_remove(i);
            } else {
                let Some(t) = cards::type_named(symbol) else {
                    return Need::No;
                };
                match short.iter_mut().find(|(name, _)| *name == t.name()) {
                    Some((_, n)) => *n += 1,
                    None => short.push((t.name(), 1)),
                }
            }
        }
        let all = (short.iter().map(|(_, n)| n).sum::<u32>()
            + colorless.saturating_sub(provided.len() as u32))
        .div_ceil(per_card);
        if all > self.energy_cap(state) {
            return Need::No;
        }
        let mut needs: Vec<Need> = short
            .into_iter()
            .map(|(t, n)| {
                let atom = Atom::Provides(Some(t));
                Need::AtLeast {
                    atom: plan.atom(atom),
                    base: self.outside(atom, state, decklist, false),
                    n: n.div_ceil(per_card),
                }
            })
            .collect();
        if all > 0 {
            let atom = Atom::Provides(None);
            needs.push(Need::AtLeast {
                atom: plan.atom(atom),
                base: self.outside(atom, state, decklist, false),
                n: all,
            });
        }
        Need::All(needs)
    }

    /// The most Energy cards that can still be attached this turn (`docs/solver.md`, "The
    /// Energy cap"): this turn's attachment if unused, plus what the decklist's card files can
    /// attach.
    fn energy_cap(&self, state: &State) -> u32 {
        let turns = u32::from(!energy_attached_this_turn(state, self.player));
        turns.saturating_add(self.attach_most)
    }

    fn count(&self, group: &CardGroup, state: &State, ids: &[Id]) -> u32 {
        self.count_atom(Atom::Group(group), state, ids)
    }

    fn count_atom(&self, atom: Atom, state: &State, ids: &[Id]) -> u32 {
        ids.iter()
            .filter(|&&id| {
                state
                    .print_of(id)
                    .and_then(|print| Some((print, self.cards.of_print(print)?)))
                    .is_some_and(|(print, card)| atom.matches(print, card))
            })
            .count() as u32
    }

    /// The atom's cards outside the prizes, counting the unknown prizes as outside: the
    /// decklist's, less the known prizes and the Lost Zone, less the discard pile when nothing
    /// takes a card from it, and (unless `in_play_counts`) less the cards in play when nothing
    /// puts one back in the hand or deck.
    fn outside(&self, atom: Atom, state: &State, decklist: &Contents, in_play_counts: bool) -> u32 {
        let me = &state.players[self.player as usize];
        let copies: u32 = decklist
            .iter()
            .filter(|(print, _)| self.cards.of_print(print).is_some_and(|c| atom.matches(print, c)))
            .map(|(_, n)| n)
            .sum();
        let mut gone = self.count_atom(atom, state, &me.prizes) + self.count_atom(atom, state, &me.lost_zone);
        if !self.returns.discard {
            gone += self.count_atom(atom, state, &me.discard);
        }
        if !in_play_counts && !self.returns.play {
            for pk in me.active.iter().chain(&me.bench) {
                gone += self.count_atom(atom, state, &pk.stack) + self.count_atom(atom, state, &pk.attached);
            }
        }
        copies.saturating_sub(gone)
    }
}

/// Every way `left` prizes can come from the classes `i..` (each `(mask, size, weights)`;
/// every card of the pool is in one), with its weight: the product of each class's weight
/// for the count taken from it.
fn splits(
    classes: &[(u32, u32, Vec<f64>)],
    i: usize,
    left: u32,
    weight: f64,
    taken: &mut Vec<u32>,
    f: &mut impl FnMut(f64, &[u32]),
) {
    if i == classes.len() {
        if left == 0 {
            f(weight, taken);
        }
        return;
    }
    let (_, size, weights) = &classes[i];
    for x in 0..=(*size).min(left) {
        let w = weights[x as usize];
        if w == 0.0 {
            continue;
        }
        taken[i] = x;
        splits(classes, i + 1, left - x, weight * w, taken, f);
    }
    taken[i] = 0;
}

/// Two weight lists multiplied as polynomials in the prizes, cut at the longer's length.
fn product(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; a.len().max(b.len())];
    for (i, x) in a.iter().enumerate().filter(|(_, x)| **x != 0.0) {
        for (j, y) in b.iter().enumerate().take(out.len() - i) {
            out[i + j] += x * y;
        }
    }
    out
}

/// The most units any Energy card of the decklist may provide (at least 1), so a count of
/// units short is at least that many cards over it.
fn most_units(cards: &crate::card_data::Cards, decklist: &Contents) -> u32 {
    decklist
        .iter()
        .filter_map(|(print, _)| cards.of_print(print))
        .map(|card| cards::energy_may_provide(card).len() as u32)
        .max()
        .unwrap_or(0)
        .max(1)
}
