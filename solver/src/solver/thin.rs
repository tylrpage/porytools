//! The rules before a big draw (M6 33, `docs/solver.md`, "Sure-out groups and the rules before
//! a draw", steps 2 and 3), for a goal that reads only the hand by "at least" counts, in the
//! horizon's turn.
//!
//! **Thin before the shuffle** (`SpeedUps::thin_before_shuffle`). While a harmless play of a
//! card in the hand is left, a Supporter whose effect is "shuffle your hand into your deck,
//! then draw n" isn't tried yet: the line that makes the play first, then plays the Supporter,
//! is at least as good.
//!
//! Why it's exact: compare the two lines at the Supporter. Without the play, the card x goes
//! into the deck and the draw is from a deck one card bigger. Couple the two draws: draw from
//! the bigger deck, and whenever x comes up, draw the next card in its place. The hand then
//! holds some card y where it would have held x and is otherwise the same, and the deck lacks
//! y where it would have held it, or holds x where the other doesn't. Everything x can do,
//! y (or the card that would have fetched x) can do too:
//! - x is harmless: its only uses are being discarded for a cost that takes any card, or
//!   played to no effect. No out not spent requires it (a discard filter that isn't "any card",
//!   a name read in play; `outs::required`, M6a 15: that only shrinks during the turn, so it
//!   stays so), the goal doesn't name it, and its play has no effect that moves a card between
//!   zones (`inert::harmless_effect`).
//! - A Tool whose card file changes only costs plays to no effect while nothing in the
//!   decklist takes a card back from the discard pile or from play (`plays_to_no_effect`).
//! - A search that would take x from the deck into the hand only trades the search card for
//!   x, a card that only counts: keeping the search card in the hand does as much.
//! - A later draw from the deck with x in it is the same coupling again.
//! - A Pokémon benched takes a place on the Bench, so benching one is harmless only while the
//!   Bench keeps room for every Pokémon a later play could want there (`room_left`).
//! - Nothing the player may use this turn reads the hand's or the deck's size (no "draw until"
//!   in the decklist): a hand one card bigger would tell the two lines apart.
//! - A card kept in the hand never lowers an "at least" goal.
//!
//! So every hand without the play is matched by a hand with it worth at least as much, with
//! the same chance. A harmless play put to sleep by order pruning was tried before this
//! position, so only one still to try here holds the Supporter back.
//!
//! No Stadium is a harmless play here (the line rules play one as a free thin for every goal,
//! judged by what it does on the board, #127: `Thin::thin_play`), and the line rules play no
//! unsupported card as a thin
//! (`Thin::thin_play`, #119; owner, 2026-12-10: "better that it doesn't thin when we don't
//! know what it does"): a card with no card file, unless `cards.json` alone gives all it does
//! (a vanilla Basic, a Basic Energy), or a Basic whose only unsupported parts are attacks
//! (#118: benching it does nothing an attack could change this turn). The reference search still holds the Supporter back for
//! one (`Thin::harmless_play`): treated as blank, the coupling holds.
//!
//! **More draws dominate** (`SpeedUps::more_draws`). Between two Supporters of that shape,
//! neither named by the goal, the one that draws fewer (its count worked out now: Lillie's
//! Determination 8 with 6 Prize cards left) isn't played while the other can be, and isn't
//! taken by a search while the other could be taken in its place. Why it's exact: the
//! smaller draw is the first n cards of the larger one, and more cards never lower an "at
//! least" goal (with the same hand- and deck-size condition). The Supporter not played stays
//! in the hand or the deck as a card no line can tell from the other: once the turn's
//! Supporter is played, both are only "some card", passing the same filters (filters read
//! kinds, never names). Iono's shape (the hand to the bottom of the deck) isn't this one.

use crate::card_data::{Card, Cards, Kind};
use crate::cards::{self, CardEffect, Script};
use crate::engine::Condition;
use crate::engine::{Command, Effect};
use crate::game::queries::{bench_limit, prizes_remaining};
use crate::game::record::Contents;
use crate::game::{Player, State};

use super::inert::harmless_script;
use super::outs::{Required, given_in_play};
use super::pieces::Needs;
use super::reach::{Returns, scripts_of};
use super::sure_outs::PiecesTracked;

/// What the rules before a draw need from the decklist.
pub(super) struct Thin {
    list: Contents,
    /// Whether the decklist can take cards back from the discard pile or from play.
    returns: Returns,
}

impl Thin {
    /// For this goal and decklist; `None` when the rules can't apply: the goal reads more than
    /// the hand, the decklist isn't known, or a card in it reads the hand's or deck's size.
    pub(super) fn new(cards: &Cards, needs: &Needs, decklist: Option<&Contents>) -> Option<Thin> {
        if !needs.only_the_hand() {
            return None;
        }
        Thin::free_thins(cards, decklist)
    }

    /// For the line rules' free thins (`thin_play`), whatever the goal reads: `None` when the
    /// decklist isn't known or a card in it reads the hand's or deck's size.
    pub(super) fn free_thins(cards: &Cards, decklist: Option<&Contents>) -> Option<Thin> {
        let list = decklist?;
        for (print, _) in list {
            let Some(def) = cards.of_print(print).and_then(|card| cards::of(&card.id)) else {
                continue;
            };
            for script in scripts_of(&def.effect) {
                for effect in script.costs.iter().chain(&script.steps) {
                    if reads_sizes(effect) {
                        return None;
                    }
                }
            }
        }
        Some(Thin {
            list: list.clone(),
            returns: Returns::of(cards, list),
        })
    }

    /// Whether the command plays a Supporter whose effect is "shuffle your hand into your
    /// deck, then draw n".
    pub(super) fn shuffles_and_draws(&self, cards: &Cards, state: &State, command: &Command) -> bool {
        let Command::PlayCard { card } = *command else {
            return false;
        };
        let Some(data) = state.print_of(card).and_then(|p| cards.of_print(p)) else {
            return false;
        };
        matches!(
            cards::of(&data.id).map(|def| &def.effect),
            Some(CardEffect::Supporter(script)) if shuffle_then_draw(script).is_some()
        )
    }

    /// The fewest and most cards the print draws if it is a Supporter that shuffles the hand
    /// in and draws, not named by the goal, worked out now.
    pub(super) fn draws(
        &self,
        cards: &Cards,
        needs: &Needs,
        state: &State,
        player: Player,
        print: &str,
    ) -> Option<(u32, u32)> {
        let data = cards.of_print(print)?;
        if needs.names(print, data) {
            return None;
        }
        draw_range(cards, state, player, print)
    }

    /// Whether the print draws fewer than another of these (`draws`) does for sure.
    pub(super) fn draws_fewer<'p>(
        &self,
        cards: &Cards,
        needs: &Needs,
        state: &State,
        player: Player,
        print: &str,
        mut others: impl Iterator<Item = &'p str>,
    ) -> bool {
        let Some((_, most)) = self.draws(cards, needs, state, player, print) else {
            return false;
        };
        others.any(|other| {
            self.draws(cards, needs, state, player, other)
                .is_some_and(|(fewest, _)| fewest > most)
        })
    }

    /// Whether a card no effect the player may still use can tell from another but by its
    /// kind and its plays: the goal doesn't name it, and no out not spent requires it (a
    /// discard filter that isn't "any card", a name read in play; `outs::required`, ticket
    /// M6a 15).
    pub(super) fn unread(&self, needs: &Needs, print: &str, card: &Card, required: &Required) -> bool {
        !needs.names(print, card) && !required.card(card)
    }

    /// Whether a Tool's or Stadium's card file plays to no effect for a goal in the hand: its
    /// continuous effects change only costs (attacks aren't made before the goal is checked; a
    /// cheaper or dearer retreat only changes the Active and which Energy go from play to the
    /// discard pile) or kinds not applied yet (M8), with no restriction, and nothing in the decklist takes a card
    /// back from the discard pile or from play. Anything else isn't a Tool's or Stadium's.
    pub(super) fn plays_to_no_effect(&self, def: Option<&cards::CardDef>) -> bool {
        use crate::engine::{ContinuousKind as C, ModifierKind as K};
        let Some(def) = def.filter(|d| matches!(d.effect, CardEffect::Tool | CardEffect::Stadium)) else {
            return false;
        };
        // A restriction (Festival Grounds' Special Conditions) can make a command legal or not.
        let only_costs = def.continuous.iter().all(|m| match &m.kind {
            C::Modifier(K::AttackCost(_) | K::RetreatCost(_)) => true,
            C::Modifier(
                K::DamageDone(_)
                | K::DamageTaken(_)
                | K::Prevent(_)
                | K::Hp(_)
                | K::Weakness(_)
                | K::Resistance(_)
                | K::PrizeCards(_)
                | K::SecondAttack,
            ) => true,
            C::Restriction(_) => false,
        });
        only_costs && !self.returns.discard && !self.returns.play
    }

    /// Whether the command is a harmless play of a card in the hand (see the module's doc),
    /// with `required` what the outs not spent require at this position: a **free thin**
    /// (`docs/solver.md`, rule 3), no way left losing anything by it. `ways` says what the
    /// ways left read: for a goal in the hand only the cards it names, and with pieces on the
    /// board also what their ways read and the Bench spots they could use after the draw.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn harmless_play(
        &self,
        cards: &Cards,
        ways: &WaysLeft,
        state: &State,
        player: Player,
        command: &Command,
        required: &Required,
    ) -> bool {
        self.free_play(cards, ways, state, player, command, required, false) == Some(ThinPlay::Free)
    }

    /// `harmless_play`'s free thin, and with `line_rules` also the bench of a Basic an out not
    /// spent requires only by its name in play, never as a cost (owner, 2026-12-10, #118):
    /// benching it can only meet that requirement, while the Bench keeps room for the rest;
    /// and a Tool or a Stadium with a card file, for every goal, judged by what it does
    /// (#127): free unless, applied by the engine on this board, it costs a way left
    /// something (`WaysLeft::costs`: a cost a way pays rises, a play a way needs is blocked, a
    /// Pokémon a way reads leaves play, or a recovery out not spent could take back what it
    /// puts in the discard pile for a way). With `line_rules`, a **costly thin** (#121) is the
    /// same play of a card no way wants that takes or worsens what a way could use: the last
    /// Bench spot, a Tool slot, a Tool or Stadium that costs a way something, the turn's
    /// Stadium play another Stadium way wants, or the Stadium in play.
    #[allow(clippy::too_many_arguments)]
    fn free_play(
        &self,
        cards: &Cards,
        ways: &WaysLeft,
        state: &State,
        player: Player,
        command: &Command,
        required: &Required,
        line_rules: bool,
    ) -> Option<ThinPlay> {
        let card = match *command {
            Command::PlayCard { card } | Command::PlayBasic { card } | Command::AttachEnergy { card, .. } => {
                card
            }
            _ => return None,
        };
        let data = cards.of_print(state.print_of(card)?)?;
        let print = state.print_of(card)?;
        // The card is not one a way left wants. A Basic an out requires only by name in play
        // is benched toward it, with the line rules' `line_rules`.
        let named_basic = line_rules
            && matches!(command, Command::PlayBasic { .. })
            && required.name_in_play(data)
            && !required.as_cost(data);
        let unread = if named_basic {
            !ways.needs.names(print, data)
        } else {
            self.unread(ways.needs, print, data, required)
        };
        // A Stadium is no thin when it is a way itself; the ways' tracking of every Stadium
        // while one is in play (one may replace it) doesn't make it one (#127).
        let tracked = ways.board.as_ref().is_some_and(|board| {
            if data.is_stadium() {
                board.tracked.stadium_ways.iter().any(|p| p == print)
            } else {
                board.tracked.cap(print).is_some()
            }
        });
        if !unread || tracked {
            return None;
        }
        let def = cards::of(&data.id);
        let effect = def.map(|def| &def.effect);
        // Free, else with the line rules costly (#121).
        let free_or_costly = |free: bool| {
            if free {
                Some(ThinPlay::Free)
            } else {
                line_rules.then_some(ThinPlay::Costly)
            }
        };
        let free = |free: bool| free.then_some(ThinPlay::Free);
        let costs = |command: &Command| ways.costs.as_ref().is_some_and(|costs| costs(command));
        match command {
            // A Stadium, by the line rules only, for every goal (#127): free unless it costs a
            // way something, the goal wants a Stadium in play, or another Stadium of the
            // decklist is a way (the turn's Stadium play is then that way's).
            Command::PlayCard { .. } if data.is_stadium() => {
                if !line_rules || !matches!(effect, Some(CardEffect::Stadium)) {
                    return None;
                }
                let stadium_part = ways.board.as_ref().is_some_and(|board| board.stadium_part);
                free_or_costly(
                    !stadium_part
                        && !self.another_stadium_way(cards, ways, data, required)
                        && !costs(command),
                )
            }
            Command::PlayCard { .. } => match effect {
                _ if data.trainer.as_deref() != Some("Item") && !data.is_tool() => None,
                None => free(true),
                Some(CardEffect::Item(script)) if line_rules && harmless_script(script) => {
                    free_or_costly(!costs(command))
                }
                Some(CardEffect::Item(script)) => free(harmless_script(script)),
                // With the line rules, for every goal (#127): free unless it costs a way
                // something or takes a slot a Tool a way reads could want. For the reference
                // search's coupling (`harmless_play`), a Tool that plays to no effect.
                Some(CardEffect::Tool) if line_rules => free_or_costly(
                    !costs(command) && self.tool_slots_kept(cards, ways, state, player, required),
                ),
                Some(CardEffect::Tool) => free(self.plays_to_no_effect(def)),
                Some(_) => None,
            },
            Command::PlayBasic { .. } => {
                let given = given_in_play(cards, state, player, &self.list);
                let no_ability = match effect {
                    None => true,
                    Some(CardEffect::Pokemon(pokemon)) => pokemon.ability.as_ref().is_none_or(|a| {
                        a.trigger.is_none() && a.one_per_turn_named.is_some_and(|n| given.contains(&n))
                    }),
                    Some(_) => false,
                };
                let spots = ways.board.as_ref().map_or(0, |board| board.spots);
                if !no_ability {
                    return None;
                }
                // One spot too few for what a way could want there: the last Bench spot.
                free_or_costly(self.room_left(cards, state, player, &given, required, spots, &data.name))
            }
            Command::AttachEnergy { onto, .. } => free(
                data.kind == Kind::Energy
                    && cards::attach_script(data).is_none()
                    // With pieces on the board, the turn's attachment while no way left reads
                    // it, onto the Active.
                    && ways.board.as_ref().is_none_or(|board| {
                        !board.tracked.attachment_read
                            && state.players[player as usize]
                                .active
                                .as_ref()
                                .is_some_and(|pk| pk.stack[0] == *onto)
                    }),
            ),
            _ => None,
        }
    }

    /// Whether the line rules play the command as a thin before the shuffle, and how: a free
    /// thin, made at once, or a costly thin, valued both ways (#121); only of a card whose play
    /// is known (`known`).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn thin_play(
        &self,
        cards: &Cards,
        ways: &WaysLeft,
        state: &State,
        player: Player,
        command: &Command,
        required: &Required,
    ) -> Option<ThinPlay> {
        let card = match *command {
            Command::PlayCard { card } | Command::PlayBasic { card } | Command::AttachEnergy { card, .. } => {
                card
            }
            _ => return None,
        };
        if !state
            .print_of(card)
            .and_then(|p| cards.of_print(p))
            .is_some_and(known)
        {
            return None;
        }
        self.free_play(cards, ways, state, player, command, required, true)
    }

    /// Whether a Tool attached keeps a slot for every Tool a way left reads (#120): a Tool the
    /// goal names, the ways on the board track or an out not spent requires, each wanting one
    /// free slot among the Pokémon in play after the thin. No way attaches a Tool yet, so this
    /// errs toward keeping the slot.
    fn tool_slots_kept(
        &self,
        cards: &Cards,
        ways: &WaysLeft,
        state: &State,
        player: Player,
        required: &Required,
    ) -> bool {
        use crate::game::queries::tool_limit;
        let read = self
            .list
            .iter()
            .filter(|(print, _)| {
                cards.of_print(print).is_some_and(|card| {
                    card.is_tool()
                        && (ways.needs.names(print, card)
                            || ways.board.as_ref().is_some_and(|board| {
                                board.tracked.cap(print).is_some()
                                    || board.tracked.board_plays.iter().any(|p| p == print)
                            })
                            || required.card(card))
                })
            })
            .count();
        if read == 0 {
            return true;
        }
        let me = &state.players[player as usize];
        let free: usize = me
            .active
            .iter()
            .chain(&me.bench)
            .map(|pk| {
                let tools = pk
                    .attached
                    .iter()
                    .filter(|&&id| {
                        state
                            .print_of(id)
                            .and_then(|p| cards.of_print(p))
                            .is_some_and(Card::is_tool)
                    })
                    .count();
                tool_limit(state, pk.stack[0]).saturating_sub(tools)
            })
            .sum();
        free > read
    }

    /// Whether another Stadium of the decklist (another name than `card`'s) is a way, so the
    /// turn's Stadium play is that way's (#127): one the ways on the board read as a way
    /// (`PiecesTracked::stadium_ways`) or one an out not spent requires. Never because it
    /// could help once drawn.
    fn another_stadium_way(&self, cards: &Cards, ways: &WaysLeft, card: &Card, required: &Required) -> bool {
        self.list.iter().any(|(print, _)| {
            cards
                .of_print(print)
                .filter(|other| other.is_stadium() && other.name != card.name)
                .is_some_and(|other| {
                    required.card(other)
                        || ways
                            .board
                            .as_ref()
                            .is_some_and(|board| board.tracked.stadium_ways.iter().any(|p| p == print))
                })
        })
    }

    /// Whether benching the Basic named `benched` keeps room for every Pokémon a later play could
    /// want on the Bench (`room_left`), `spots` of them the wanted Pokémon of the ways left not
    /// in play: a requirement's bench never takes a spot a way to the goal needs (#122).
    pub(super) fn room_for(
        &self,
        cards: &Cards,
        state: &State,
        player: Player,
        required: &Required,
        spots: usize,
        benched: &str,
    ) -> bool {
        let given = given_in_play(cards, state, player, &self.list);
        self.room_left(cards, state, player, &given, required, spots, benched)
    }

    /// Whether, with one more Pokémon on the Bench, it keeps room for every Pokémon a later
    /// play could want there, once cards are drawn: each Basic of the decklist outside play
    /// with an Ability (one per name when the Ability is one a turn by name, none when one in
    /// play gives it), one of each name an out not spent requires in play while none is, and
    /// `spots` more for the wanted Pokémon of the ways left not in play. The Pokémon benched,
    /// `benched`, meets its own name's requirement.
    #[allow(clippy::too_many_arguments)]
    fn room_left(
        &self,
        cards: &Cards,
        state: &State,
        player: Player,
        given: &[&str],
        required: &Required,
        spots: usize,
        benched: &str,
    ) -> bool {
        let me = &state.players[player as usize];
        let in_play: Vec<&Card> = me
            .active
            .iter()
            .chain(&me.bench)
            .flat_map(|pk| &pk.stack)
            .filter_map(|&id| cards.of_print(state.print_of(id)?))
            .collect();
        let mut wanted = 0usize;
        let mut names: Vec<&str> = Vec::new();
        for (print, copies) in &self.list {
            let Some(card) = cards.of_print(print).filter(|c| c.is_basic_pokemon()) else {
                continue;
            };
            let outside =
                (*copies as usize).saturating_sub(in_play.iter().filter(|c| c.id == card.id).count());
            if outside == 0 {
                continue;
            }
            if required.name_in_play(card)
                && !in_play.iter().any(|c| c.name == card.name)
                && !names.contains(&card.name.as_str())
            {
                if card.name == benched {
                    continue;
                }
                names.push(&card.name);
                wanted += 1;
                continue;
            }
            let Some(CardEffect::Pokemon(pokemon)) = cards::of(&card.id).map(|def| &def.effect) else {
                continue;
            };
            let Some(ability) = &pokemon.ability else {
                continue;
            };
            match ability.one_per_turn_named {
                Some(n) if given.contains(&n) || names.contains(&n) => {}
                Some(n) => {
                    names.push(n);
                    wanted += 1;
                }
                None => wanted += outside,
            }
        }
        me.bench.len() + 1 + wanted + spots <= bench_limit(state, player)
    }
}

/// How the line rules play a thin before the shuffle (`Thin::thin_play`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ThinPlay {
    /// No way left loses anything by it: always made.
    Free,
    /// It takes or worsens something a way left could use, ways being left after it: valued
    /// made and not, the better kept (#121).
    Costly,
}

/// Whether a thin's play costs a way left something (`WaysLeft::costs`).
pub(super) type Costs<'w> = Box<dyn Fn(&Command) -> bool + 'w>;

/// What the ways left read, for the free thins (`Thin::harmless_play`).
pub(super) struct WaysLeft<'w, 'g> {
    /// The cards the goal names.
    pub(super) needs: &'w Needs<'g>,
    /// With pieces on the board, what their ways read.
    pub(super) board: Option<BoardWays>,
    /// With the line rules: whether a thin's play of a Tool, a Stadium or an Item, applied by
    /// the engine on this board, costs a way left something (`Rules::thin_costs`, #127).
    pub(super) costs: Option<Costs<'w>>,
}

/// What the ways left with pieces on the board read, for the free thins.
pub(super) struct BoardWays {
    /// The cards the ways read, and whether one reads the turn's attachment.
    pub(super) tracked: PiecesTracked,
    /// The Bench spots the ways could use once cards are drawn: one for each wanted Pokémon
    /// not in play that no Pokémon in play can evolve into.
    pub(super) spots: usize,
    /// Whether an alternative of the goal wants a Stadium in play: the turn's Stadium play and
    /// the Stadium in play are then the goal's.
    pub(super) stadium_part: bool,
}

/// What a Tool's or Stadium's continuous effect can do to the ways left, read from its card
/// file (#120, #127): what the draw groups and a card not in play yet go by, where the engine
/// can't apply it on this board.
#[derive(PartialEq)]
enum Change {
    /// A lower Retreat or attack cost, or no Special Conditions (Festival Grounds' cure).
    Helps,
    /// Read by no way this turn: damage, Weakness, Resistance, Prize cards, HP, a second attack (attacks aren't
    /// made before the goal is checked; the engine applies these in M8).
    Unread,
    /// A higher cost.
    Raises,
    /// Anything else: a cost set to a value, a restriction that blocks a play.
    Other,
}

fn change(effect: &crate::engine::ContinuousEffect) -> Change {
    use crate::engine::continuous::{CostChange, Restriction};
    use crate::engine::{ContinuousKind as C, ModifierKind as K};
    match &effect.kind {
        C::Modifier(K::AttackCost(change) | K::RetreatCost(change)) => match change {
            CostChange::Less(_) => Change::Helps,
            CostChange::More(_) => Change::Raises,
            CostChange::Set(_) => Change::Other,
        },
        C::Modifier(
            K::DamageDone(_)
            | K::DamageTaken(_)
            | K::Prevent(_)
            | K::Hp(_)
            | K::Weakness(_)
            | K::Resistance(_)
            | K::PrizeCards(_)
            | K::SecondAttack,
        ) => Change::Unread,
        C::Restriction(Restriction::NoSpecialConditions) => Change::Helps,
        C::Restriction(_) => Change::Other,
    }
}

/// Whether a Tool's or Stadium's card file only helps the ways left or is read by none: each
/// of its continuous effects a lower cost or read by no way (`Change`). None without a card
/// file. The draw groups count such a Tool by its kind (`Playable`).
pub(super) fn free_effect(def: Option<&cards::CardDef>) -> bool {
    def.filter(|d| matches!(d.effect, CardEffect::Tool | CardEffect::Stadium))
        .is_some_and(|def| {
            def.continuous
                .iter()
                .all(|e| matches!(change(e), Change::Helps | Change::Unread))
        })
}

/// Whether a Tool's or Stadium's card file can lower what a way does with one of `cards`, a
/// card not in play yet that the engine can't apply it to on this board (#127): a restriction
/// that blocks a play, or with `attack_costs` an attack cost raised or set, applying to the
/// player's Pokémon, whose filter the card passes. A Retreat Cost is the Active's, which the
/// engine reads on the board. Without a card file, what it does isn't known: it can.
pub(super) fn lowers_for(def: Option<&cards::CardDef>, cards: &[&Card], attack_costs: bool) -> bool {
    use crate::engine::continuous::Role;
    use crate::engine::{ContinuousKind as C, ModifierKind as K};
    let Some(def) = def else {
        return true;
    };
    def.continuous.iter().any(|e| {
        let read = match &e.kind {
            C::Restriction(_) => true,
            C::Modifier(K::AttackCost(_)) => attack_costs,
            C::Modifier(_) => false,
        };
        read && matches!(change(e), Change::Raises | Change::Other)
            && !matches!(e.target.role, Role::Opponent | Role::OpponentsActive)
            && cards
                .iter()
                .any(|card| e.target.filter.as_ref().is_none_or(|f| f.passes(card)))
    })
}

/// Whether a Tool's or Stadium's card file lowers a Retreat Cost.
pub(super) fn lowers_retreat(def: Option<&cards::CardDef>) -> bool {
    use crate::engine::{ContinuousKind as C, ModifierKind as K};
    def.is_some_and(|def| {
        def.continuous
            .iter()
            .any(|e| matches!(e.kind, C::Modifier(K::RetreatCost(_))) && change(e) == Change::Helps)
    })
}

/// Whether a Stadium's or Tool's card file raises or sets a Retreat Cost (or there is no card
/// file: what it does isn't known).
pub(super) fn raises_retreat(def: Option<&cards::CardDef>) -> bool {
    use crate::engine::{ContinuousKind as C, ModifierKind as K};
    def.is_none_or(|def| {
        def.continuous.iter().any(|e| {
            matches!(e.kind, C::Modifier(K::RetreatCost(_)))
                && matches!(change(e), Change::Raises | Change::Other)
        })
    })
}

/// Whether the card's play is known: the card is supported (`cards::status`: its card file,
/// or what `cards.json` alone gives, a vanilla Pokémon or a Basic Energy), or it is a Basic
/// Pokémon whose only unsupported parts are attacks (benching it does nothing an attack could
/// change this turn; owner, 2026-12-10, #118). The line rules play no other unsupported card
/// as a thin (#119). The status the player sees doesn't change.
pub(super) fn known(card: &Card) -> bool {
    if cards::status(card) != cards::Status::Unsupported {
        return true;
    }
    card.is_basic_pokemon()
        && cards::support::missing(card, &cards::support::OFFERED)
            .iter()
            .all(|part| {
                part.name
                    .is_some_and(|name| card.attacks.iter().any(|a| a.name == name))
            })
}

/// The fewest and most cards the print draws, worked out now, if it is a Supporter whose
/// effect is "shuffle your hand into your deck, then draw n".
pub(super) fn draw_range(cards: &Cards, state: &State, player: Player, print: &str) -> Option<(u32, u32)> {
    let data = cards.of_print(print)?;
    let Some(CardEffect::Supporter(script)) = cards::of(&data.id).map(|def| &def.effect) else {
        return None;
    };
    let (count, instead) = shuffle_then_draw(script)?;
    Some(match instead {
        None => (count, count),
        Some((condition, n)) => match condition.prizes_exactly() {
            Some(k) => {
                let n = if prizes_remaining(state, player) == k {
                    n
                } else {
                    count
                };
                (n, n)
            }
            None => (count.min(n), count.max(n)),
        },
    })
}

/// The draw of a script that is "shuffle your hand into your deck, then draw n": its count
/// and the count instead while a condition holds.
pub(super) fn shuffle_then_draw(script: &Script) -> Option<(u32, Option<(Condition, u32)>)> {
    if !script.conditions.is_empty() || !script.costs.is_empty() {
        return None;
    }
    match script.steps.as_slice() {
        [
            Effect::ShuffleHandIntoDeck { .. },
            Effect::Draw { count, instead, .. },
        ] => Some((*count, *instead)),
        _ => None,
    }
}

/// Whether the effect reads the hand's or the deck's size.
fn reads_sizes(effect: &Effect) -> bool {
    effect.walk().any(|f| f.reads_sizes)
}

#[cfg(test)]
mod tests {
    use super::known;
    use crate::cards::{self, testing};

    #[test]
    fn a_basic_unsupported_only_for_its_attacks_is_known() {
        // Owner, 2026-12-10 (#118): benching a Basic does nothing an attack could change this
        // turn, so one whose only unsupported parts are attacks can be a free thin. It stays
        // unsupported on the site.
        let card = testing::cards()
            .iter()
            .find(|c| {
                c.is_basic_pokemon()
                    && c.abilities.is_empty()
                    && c.attacks.iter().any(|a| !a.text.is_empty())
                    && cards::of(&c.id).is_none()
                    && cards::status(c) == cards::Status::Unsupported
            })
            .expect("a Basic with no Ability, an attack with text and no card file");
        assert!(known(card), "{}", card.name);
    }

    #[test]
    fn a_basic_with_an_unsupported_ability_is_not_known() {
        let card = testing::cards()
            .iter()
            .find(|c| {
                c.is_basic_pokemon()
                    && !c.abilities.is_empty()
                    && cards::of(&c.id).is_none()
                    && cards::status(c) == cards::Status::Unsupported
            })
            .expect("a Basic with an Ability and no card file");
        assert!(!known(card), "{}", card.name);
    }
}
