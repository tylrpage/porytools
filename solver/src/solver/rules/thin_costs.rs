//! What a thin before a shuffle costs the ways left, judged by what the card does (#127,
//! `docs/solver.md`, rule 3; owner, 2026-12-10: "judge a card by what its effect actually
//! does on this board and decklist"). The same engine check the board ways use to turn an
//! effect off (`Rules::off_plays`), read the other way: the play is applied by the engine on
//! this board and the ways left are read before and after it.

use crate::card_data::Card;
use crate::cards;
use crate::engine::continuous;
use crate::engine::{Command, Session};
use crate::game::action::Zone;
use crate::profile::profile;

use super::super::outs::usable_script;
use super::{Rules, command_card, known_deck};
use crate::game::queries::supporter_played_this_turn;

impl Rules<'_, '_> {
    /// Whether a thin's play of a Tool, a Stadium or an Item costs a way left something
    /// (`WaysLeft::costs`):
    /// - applied by the engine (a Tool or a Stadium): a Pokémon of the player leaves play; a
    ///   play the engine allowed before is refused after it (but another Tool or Stadium: the
    ///   Tool slots and the turn's Stadium play are their own checks; and the retreat and the
    ///   attacks, read by the ways below); a wanted Pokémon in play newly stopped or short of
    ///   more Energy; the Retreat Cost raised while a way moves X into the Active Spot;
    /// - for a card not in play yet (a card that can be X of a Can attack way, a Pokémon that is
    ///   an out), read from the card file (`thin::lowers_for`): an attack cost raised or a play
    ///   blocked;
    /// - a recovery out not spent could take back a card the play puts in the discard pile (the
    ///   Item played, the Stadium replaced, or the Energy a retreat would have discarded when
    ///   the Retreat Cost falls) that a way wants (`recovered_for_a_way`).
    ///
    /// A play the engine doesn't follow back to the player's commands costs something.
    pub(super) fn thin_costs(&self, s: &Session, command: &Command) -> bool {
        profile!("rules: thin_costs");
        let state = s.state();
        let player = self.search.player;
        let Some(id) = command_card(command) else {
            return false;
        };
        let Some(card) = s.card(id) else {
            return false;
        };
        if !card.is_tool() && !card.is_stadium() {
            // An Item: only what it puts in the discard pile, itself.
            let print = state.print_of(id).unwrap_or_default();
            return self.recovered_for_a_way(s, &[(print, card)]);
        }
        let Some(after) = self.simulate(s, command) else {
            return true;
        };
        let count = |at: &Session| {
            let me = &at.state().players[player as usize];
            me.active.iter().count() + me.bench.len()
        };
        if count(&after) < count(s) {
            return true;
        }
        // A play a way needs, allowed before and refused after.
        let refused: Vec<Command> = after
            .legal_commands()
            .into_iter()
            .filter(|(_, verdict)| verdict.is_err())
            .map(|(command, _)| command)
            .collect();
        let blocked = self.legal(s).into_iter().any(|before| {
            let other = command_card(&before)
                .filter(|&other| other != id)
                .and_then(|other| s.card(other));
            let own_check = match &before {
                Command::PlayCard { .. } => other.is_none_or(|c| c.is_tool() || c.is_stadium()),
                Command::Retreat { .. } | Command::Attack { .. } | Command::EndTurn => true,
                _ => command_card(&before) == Some(id),
            };
            !own_check && refused.contains(&before)
        });
        if blocked {
            return true;
        }
        // The board ways: a wanted Pokémon in play stopped or short of more, the retreat dearer.
        let retreat = |at: &Session| continuous::retreat_cost(at, player);
        // Every alternative's: the draw chooses the alternative again.
        let ways: Vec<&super::board::Wanted> = self
            .board
            .iter()
            .flat_map(|b| &b.alternatives)
            .flat_map(|a| &a.wanted)
            .collect();
        for &way in &ways {
            if let Some((x, cost)) = self.target_x(s, way)
                && ((self.stopped(&after, way, x) && !self.stopped(s, way, x))
                    || self.short(&after, x, &cost, &[]) > self.short(s, x, &cost, &[]))
            {
                return true;
            }
            if way.place == crate::solver::Place::Active
                && !self.x_active(s, way)
                && retreat(&after) > retreat(s)
            {
                return true;
            }
        }
        // The cards not in play yet that a way uses, read from the card file.
        let def = cards::of(&card.id);
        let decklist = self.decklist_prints(s);
        let cards = self.search.cards;
        let in_play: Vec<&str> = self.in_play(s).iter().map(|pk| pk.top_print).collect();
        let xs: Vec<&Card> = decklist
            .iter()
            .filter(|print| !in_play.contains(&print.as_str()))
            .filter_map(|print| {
                let x = cards.of_print(print)?;
                ways.iter()
                    .any(|way| way.can_attack() && self.is_x(way, print, x))
                    .then_some(x)
            })
            .collect();
        if super::super::thin::lowers_for(def, &xs, true) {
            return true;
        }
        let (outs, _) = self.outs_and_kinds(s);
        let out_pokemon: Vec<&Card> = decklist
            .iter()
            .filter(|print| !in_play.contains(&print.as_str()) && outs.kind_of(print).is_some())
            .filter_map(|print| {
                cards
                    .of_print(print)
                    .filter(|c| c.kind == crate::card_data::Kind::Pokemon)
            })
            .collect();
        if super::super::thin::lowers_for(def, &out_pokemon, false) {
            return true;
        }
        // What the play puts in the discard pile, for a recovery.
        let mut discarded: Vec<(&str, &Card)> = Vec::new();
        if card.is_stadium() {
            for &old in &state.stadium {
                if let (Some(print), Some(old)) = (state.print_of(old), s.card(old)) {
                    discarded.push((print, old));
                }
            }
        }
        if retreat(&after) < retreat(s)
            && let Some(active) = &state.players[player as usize].active
        {
            for &energy in &active.attached {
                if let (Some(print), Some(e)) = (state.print_of(energy), s.card(energy))
                    && e.kind == crate::card_data::Kind::Energy
                {
                    discarded.push((print, e));
                }
            }
        }
        self.recovered_for_a_way(s, &discarded)
    }

    /// Whether a recovery out not spent (a card in the hand or the deck whose effect takes a
    /// card from the discard pile into the hand, usable this turn) could take back one of
    /// `cards`, a card a way wants (the goal names it, the ways on the board read it, or an out
    /// not spent requires it). Read from the outs, never the decklist (#127, superseding #56).
    pub(super) fn recovered_for_a_way(&self, s: &Session, cards: &[(&str, &Card)]) -> bool {
        if cards.is_empty() {
            return false;
        }
        let state = s.state();
        let player = self.search.player;
        let played = supporter_played_this_turn(state, self.search.cards, player);
        let takes_back = |card: &Card, back: &[(&str, &Card)]| -> Vec<usize> {
            usable_script(card, played, &[]).map_or_else(Vec::new, |script| {
                (0..back.len())
                    .filter(|&i| {
                        script.steps.iter().any(|e| {
                            e.facts().search.is_some_and(|f| {
                                f.from == Zone::Discard && f.to == Zone::Hand && f.filter.passes(back[i].1)
                            })
                        })
                    })
                    .collect()
            })
        };
        // The cards some recovery out not spent could take back, then whether a way wants one.
        let mut back: Vec<usize> = Vec::new();
        let deck = known_deck(s, player);
        let outs = state.players[player as usize]
            .hand
            .iter()
            .filter_map(|&id| s.card(id))
            .chain(
                deck.iter()
                    .filter(|(_, n)| *n > 0)
                    .filter_map(|(print, _)| self.search.cards.of_print(print)),
            );
        for out in outs {
            for i in takes_back(out, cards) {
                if !back.contains(&i) {
                    back.push(i);
                }
            }
        }
        if back.is_empty() {
            return false;
        }
        let required = self.search.required(s);
        let tracked = self.board.is_some().then(|| self.pieces_tracked(s));
        back.into_iter().any(|i| {
            let (print, card) = cards[i];
            self.search.needs.names(print, card)
                || required.card(card)
                || tracked.as_ref().is_some_and(|t| t.cap(print).is_some())
        })
    }
}
