//! The board rules of the pieces on the one loop (tickets M6b 16 and 17, `docs/solver.md`, "One
//! model: goal parts declare pieces"). A piece's **ways** are the goal's alternatives beside its
//! `or`s: how X gets into play (from the hand, benched or evolved: `Put::Plain`; Rare Candy:
//! `Put::Candy`) and, for the Active Spot, how it gets there (already, evolving the Active:
//! `Move::Stay`; a switching card; the retreat). Each draw group chooses again among them
//! (`Rules::chosen_again`). A Can attack part adds the Energy piece (accelerate, attach) and
//! Nothing stops it (turning an effect off, switching X out), each a board rule of its piece.
//!
//! A way's needs are the cards it still wants in the hand, read from the board at each step
//! (`Rules::needs_now`): the getting rules find them like any card a way needs. The board
//! rules play them as soon as they can, before any getting rule and before a shuffle (a play
//! toward a piece is never held back through one); where two plays toward the piece compete
//! (which of two Pokémon to evolve, the one attachment wanted by X and by the retreat, the
//! Energy a drawing Ability would discard), each is an option, valued.
//!
//! What they read is in the view (`docs/solver.md`, "Exactness"): the board, the turn's
//! facts, and the cards of the ways in the hand, all tracked by the pieces' draw groups
//! (`piece_outs.rs`, `Rules::pieces_tracked`).

use crate::card_data::{Card, Cards, Kind};
use crate::cards;
use crate::engine::continuous;
use crate::engine::{ChoiceKind, Command, Effect, Pause, Pick, Session};
use crate::game::action::{ChangeKind, ConditionKind};
use crate::game::queries::{
    energy_attached_this_turn, retreated_this_turn, stadium_played_this_turn, supporter_played_this_turn,
};
use crate::game::{Id, Print};

use super::super::line::Piece;
use super::super::pieces::{self, Need};
use super::super::{CardGroup, Goal, Place, SolveError};
use super::way_facts::{
    Ask, Cost, attaches, deck_searches, discards_tools, drawing_ability, energy_type, has_a_way,
    makes_bench_room, rare_candy, switching,
};
use super::{Decision, Rules, Step, one_or_options};

/// One of the goal's alternatives (its `or`s and the pieces' ways spread out): its In hand
/// needs and its list of wanted Pokémon (`docs/solver.md`, "The list").
#[derive(Clone, Debug)]
pub(super) struct Alternative<'g> {
    pub(super) hand: Vec<Need<'g>>,
    pub(super) wanted: Vec<Wanted>,
    /// The Stadium in play it wants (an In play part naming Stadiums, `docs/solver.md`, "A
    /// Stadium in play"): a piece of its own, whoever played it.
    pub(super) stadium: Option<&'g CardGroup>,
    /// The Stadium part's index (`NoWay::part`).
    pub(super) stadium_part: u32,
}

/// A wanted Pokémon (`GLOSSARY.md`): the cards that can be it (X), where, the Energy asked of
/// it, and the way the alternative takes for it (how X gets into play and, for the Active Spot,
/// there).
#[derive(Clone, Debug)]
pub(super) struct Wanted {
    pub(super) x: CardGroup,
    /// The attacks of its Can attack parts: X must be able to use each (the Energy piece and
    /// Nothing stops it), each paid on its own from the same attached Energy.
    pub(super) attacks: Vec<String>,
    pub(super) place: Place,
    pub(super) put: Put,
    pub(super) moved: Move,
    /// Its Energy attached parts' Energy piece: the units X must have (`Ask::Units`).
    pub(super) units: Vec<Ask>,
    /// For each attack, the Energy cards of the decklist whose units pay each symbol of its
    /// cost, one group per symbol, typed symbols first; then for each Energy attached part, the
    /// Energy cards that count: what the Energy piece's need names.
    pub(super) energy: Vec<CardGroup>,
    /// Its part's number: an In play part of N is N wanted Pokémon (`docs/solver.md`, "The
    /// list"), 1 for the rest.
    pub(super) count: u32,
    /// Which of them, from 0: met by the `copy + 1`th Pokémon of the group where the part wants
    /// it (`Rules::x_placed`), so the copies are met by Pokémon of their own.
    pub(super) copy: u32,
    /// Its goal part's index (`NoWay::part`); a folded one keeps the first part's.
    pub(super) part: u32,
}

impl Wanted {
    /// Whether the way has the Energy piece (Can attack, Energy attached).
    pub(super) fn has_energy(&self) -> bool {
        self.can_attack() || !self.units.is_empty()
    }

    /// Whether it has a Can attack part (Nothing stops it, the Active Spot).
    pub(super) fn can_attack(&self) -> bool {
        !self.attacks.is_empty()
    }

    /// Whether the two are copies of one In play part of N: each needs a Pokémon of its own.
    pub(super) fn copies(&self, other: &Wanted) -> bool {
        self.count > 1
            && self.count == other.count
            && self.copy != other.copy
            && self.x == other.x
            && self.place == other.place
    }

    /// The most Pokémon the place holds: the Active Spot one, the Bench its limit, in play both.
    pub(super) fn room(&self, bench_limit: usize) -> u32 {
        match self.place {
            Place::Active => 1,
            Place::Bench => bench_limit as u32,
            Place::InPlay => 1 + bench_limit as u32,
        }
    }

    /// Folds another part's wanted Pokémon of the same name into this one (`docs/solver.md`,
    /// "Same copy"): one copy meeting both, by one way. None when their ways differ (the put,
    /// or the move of two Can attack parts): that copy is the other alternative's.
    fn fold(&self, other: &Wanted) -> Option<Wanted> {
        if self.put != other.put {
            return None;
        }
        let moved = match (self.moved, other.moved) {
            (a, Move::None) => a,
            (Move::None, b) => b,
            (a, b) if a == b => a,
            _ => return None,
        };
        let mut out = self.clone();
        out.moved = moved;
        if other.place == Place::Active {
            out.place = Place::Active;
        }
        for attack in &other.attacks {
            if !out.attacks.contains(attack) {
                out.attacks.push(attack.clone());
            }
        }
        for ask in &other.units {
            if !out.units.contains(ask) {
                out.units.push(*ask);
            }
        }
        for group in &other.energy {
            if !out.energy.contains(group) {
                out.energy.push(group.clone());
            }
        }
        Some(out)
    }
}

/// How X gets into play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Put {
    /// A Basic X benched, or X evolving a Pokémon in play.
    Plain,
    /// Rare Candy evolving a Basic in play into X.
    Candy,
}

/// How X gets into the Active Spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    /// The part doesn't need the Active Spot.
    None,
    /// X Active already, or put onto the Active Pokémon.
    Stay,
    /// A switching card from the hand.
    Switch,
    /// The Active's retreat, after the turn's attachment onto it when it needs one more unit.
    Retreat,
}

/// The cards of the decklist the ways read, as groups the needs can name.
#[derive(Default)]
pub(super) struct WayCards {
    pub(super) candy: CardGroup,
    pub(super) switch: CardGroup,
    pub(super) energy: CardGroup,
}

impl WayCards {
    pub(super) fn of(cards: &Cards, decklist: &[(Print, u32)]) -> WayCards {
        let mut out = WayCards::default();
        for (print, _) in decklist {
            let Some(card) = cards.of_print(print) else {
                continue;
            };
            if rare_candy(card) {
                out.candy.prints.push(print.clone());
            }
            if switching(card) {
                out.switch.prints.push(print.clone());
            }
            if card.kind == Kind::Energy && cards::attach_script(card).is_none() {
                out.energy.prints.push(print.clone());
            }
        }
        out
    }
}

/// The groups of a Can attack part's Energy piece: for each symbol of the attack's cost on the
/// first card of the decklist that can be X, the decklist's Energy cards whose units pay it.
fn energy_groups(cards: &Cards, decklist: &[(Print, u32)], pokemon: &str, attack: &str) -> Vec<CardGroup> {
    let Some(x) = decklist.iter().find_map(|(print, _)| {
        cards
            .of_print(print)
            .filter(|c| c.name == pokemon && c.attacks.iter().any(|a| a.name == attack))
    }) else {
        return Vec::new();
    };
    let cost = x
        .attacks
        .iter()
        .find(|a| a.name == attack)
        .map(|a| a.cost.clone())
        .unwrap_or_default();
    let colorless = crate::engine::Type::Colorless.name();
    let mut symbols: Vec<&str> = Vec::new();
    for symbol in cost
        .iter()
        .filter(|s| *s != colorless)
        .chain(cost.iter().filter(|s| *s == colorless))
    {
        if !symbols.contains(&symbol.as_str()) {
            symbols.push(symbol);
        }
    }
    symbols
        .into_iter()
        .map(|symbol| CardGroup {
            names: Vec::new(),
            prints: decklist
                .iter()
                .filter(|(print, _)| {
                    cards.of_print(print).is_some_and(|card| {
                        cards::energy_provided(card, x)
                            .iter()
                            .any(|unit| unit.pays(symbol))
                    })
                })
                .map(|(print, _)| print.clone())
                .collect(),
        })
        .collect()
}

/// The group of an Energy attached part's Energy piece: the decklist's Energy cards that may
/// count for the type (any Energy card for Any).
fn counted_energy(
    cards: &Cards,
    decklist: &[(Print, u32)],
    ty: Option<crate::engine::Type>,
) -> Vec<CardGroup> {
    vec![CardGroup {
        names: Vec::new(),
        prints: decklist
            .iter()
            .filter(|(print, _)| {
                cards.of_print(print).is_some_and(|card| {
                    card.kind == Kind::Energy
                        && ty.is_none_or(|ty| {
                            cards::energy_may_provide(card)
                                .iter()
                                .any(|unit| unit.counts_for(ty.name()))
                        })
                })
            })
            .map(|(print, _)| print.clone())
            .collect(),
    }]
}

/// The goal's alternatives with the pieces' ways spread out: each the In hand needs and a list
/// of wanted Pokémon, one per board part of an `and`, Can attack and Energy attached parts of
/// the same name folded into one (`docs/solver.md`, "Several board parts in one `and`"). `None`
/// for a goal with another part. `first` is the goal's first part's index (`NoWay::part`).
pub(super) fn alternatives<'g>(
    goal: &'g Goal,
    first: u32,
    ways: &WayCards,
    cards: &Cards,
    decklist: &[(Print, u32)],
) -> Option<Vec<Alternative<'g>>> {
    let spread =
        |x: CardGroup, attacks: Vec<String>, units: Vec<Ask>, place: Place, energy: Vec<CardGroup>| {
            let mut puts = vec![Put::Plain];
            if !ways.candy.prints.is_empty() {
                puts.push(Put::Candy);
            }
            let moves = match place {
                Place::Active => {
                    let mut moves = vec![Move::Stay];
                    if !ways.switch.prints.is_empty() {
                        moves.push(Move::Switch);
                    }
                    moves.push(Move::Retreat);
                    moves
                }
                _ => vec![Move::None],
            };
            let mut out = Vec::new();
            for &put in &puts {
                for &moved in &moves {
                    out.push(Alternative {
                        hand: Vec::new(),
                        wanted: vec![Wanted {
                            x: x.clone(),
                            attacks: attacks.clone(),
                            units: units.clone(),
                            place,
                            put,
                            moved,
                            energy: energy.clone(),
                            count: 1,
                            copy: 0,
                            part: first,
                        }],
                        stadium: None,
                        stadium_part: 0,
                    });
                }
            }
            out
        };
    Some(match goal {
        Goal::InHand { .. } => {
            let needs = pieces::alternatives(goal)?;
            needs
                .iter()
                .map(|p| Alternative {
                    hand: pieces::needs(p),
                    wanted: Vec::new(),
                    stadium: None,
                    stadium_part: 0,
                })
                .collect()
        }
        // A Stadium in play: a piece of its own, not a wanted Pokémon.
        Goal::InPlay {
            cards: x,
            place: Place::InPlay,
            at_least: 1,
        } if stadiums_only(x, cards) => vec![Alternative {
            hand: Vec::new(),
            wanted: Vec::new(),
            stadium: Some(x),
            stadium_part: first,
        }],
        // N wanted Pokémon of the group at the place, each with its own way.
        Goal::InPlay {
            cards: x,
            place,
            at_least: n @ 1..,
        } => {
            let one = spread(x.clone(), Vec::new(), Vec::new(), *place, Vec::new());
            let mut all = vec![Alternative {
                hand: Vec::new(),
                wanted: Vec::new(),
                stadium: None,
                stadium_part: 0,
            }];
            for copy in 0..*n {
                let mut next = Vec::new();
                for a in &all {
                    for b in &one {
                        let mut both = a.clone();
                        both.wanted.extend(b.wanted.iter().map(|w| Wanted {
                            count: *n,
                            copy,
                            ..w.clone()
                        }));
                        next.push(both);
                    }
                }
                all = next;
            }
            all
        }
        Goal::CanAttack { pokemon, attack } => spread(
            CardGroup {
                names: vec![pokemon.clone()],
                prints: Vec::new(),
            },
            vec![attack.clone()],
            Vec::new(),
            Place::Active,
            energy_groups(cards, decklist, pokemon, attack),
        ),
        // The Energy piece, on an X in play (put there first when none is).
        Goal::EnergyAttached {
            pokemon,
            energy,
            at_least,
        } => {
            let ty = energy_type(energy);
            spread(
                CardGroup {
                    names: vec![pokemon.clone()],
                    prints: Vec::new(),
                },
                Vec::new(),
                vec![Ask::Units {
                    ty,
                    at_least: *at_least,
                }],
                Place::InPlay,
                counted_energy(cards, decklist, ty),
            )
        }
        Goal::Or { parts } => {
            let mut all = Vec::new();
            let mut at = first;
            for part in parts {
                all.extend(alternatives(part, at, ways, cards, decklist)?);
                at += part.part_count();
            }
            all
        }
        Goal::And { parts } => {
            let mut all = vec![Alternative {
                hand: Vec::new(),
                wanted: Vec::new(),
                stadium: None,
                stadium_part: 0,
            }];
            let mut at = first;
            for part in parts {
                let alts = alternatives(part, at, ways, cards, decklist)?;
                at += part.part_count();
                let mut next = Vec::new();
                for a in &all {
                    'b: for b in &alts {
                        let mut both = a.clone();
                        both.hand.extend(b.hand.iter().copied());
                        match (both.stadium, b.stadium) {
                            (_, None) => {}
                            (None, Some(g)) => {
                                both.stadium = Some(g);
                                both.stadium_part = b.stadium_part;
                            }
                            (Some(old), Some(g)) if old == g => {}
                            // Two Stadium parts of different cards: not answered yet.
                            _ => return None,
                        }
                        for w in &b.wanted {
                            // Same-name Can attack and Energy attached parts fold.
                            match both
                                .wanted
                                .iter()
                                .position(|v| v.has_energy() && w.has_energy() && v.x == w.x)
                            {
                                Some(i) => match both.wanted[i].fold(w) {
                                    Some(folded) => both.wanted[i] = folded,
                                    None => continue 'b,
                                },
                                None => both.wanted.push(w.clone()),
                            }
                        }
                        next.push(both);
                    }
                }
                all = next;
            }
            all.into_iter()
                .filter_map(|a| one_active_spot(a, cards, decklist))
                .collect()
        }
        _ => return None,
    })
}

/// Whether the group names Stadiums only: an In play part of it is a Stadium in play.
fn stadiums_only(group: &CardGroup, cards: &Cards) -> bool {
    (!group.prints.is_empty() || !group.names.is_empty())
        && group
            .prints
            .iter()
            .all(|p| cards.of_print(p).is_some_and(Card::is_stadium))
        && group.names.iter().all(|n| {
            let named = cards.named(n);
            !named.is_empty() && named.iter().all(|c| c.is_stadium())
        })
}

/// The Active Spot holds one Pokémon (`docs/solver.md`, "How the choices multiply"): of an
/// alternative's wanted Pokémon that must be Active, the first takes its put and move; a later
/// one that a card of the decklist can be together with the first takes the same move (other
/// combinations are dropped); one that no card can be together with it has no way to the Active
/// Spot (`Move::None`: the Active piece with no way), kept once.
fn one_active_spot<'g>(
    mut a: Alternative<'g>,
    cards: &Cards,
    decklist: &[(Print, u32)],
) -> Option<Alternative<'g>> {
    let actives: Vec<usize> = (0..a.wanted.len())
        .filter(|&i| a.wanted[i].place == Place::Active)
        .collect();
    let Some((&first, rest)) = actives.split_first() else {
        return Some(a);
    };
    for &i in rest {
        let shared = decklist.iter().any(|(print, _)| {
            cards.of_print(print).is_some_and(|card| {
                card.kind == Kind::Pokemon
                    && super::names(&a.wanted[first].x, print, card)
                    && super::names(&a.wanted[i].x, print, card)
            })
        });
        if shared {
            if a.wanted[i].moved != a.wanted[first].moved {
                return None;
            }
        } else {
            if a.wanted[i].moved != Move::Stay || a.wanted[i].put != Put::Plain {
                return None;
            }
            a.wanted[i].moved = Move::None;
        }
    }
    Some(a)
}

/// Whether the way has no way to the Active Spot: it must be Active, and another wanted Pokémon
/// that no card can be together with it holds the spot (`one_active_spot`).
pub(super) fn spot_taken(way: &Wanted) -> bool {
    way.place == Place::Active && way.moved == Move::None
}

/// The board rules' answer at a decision.
pub(super) enum BoardPlay {
    Decided(Decision),
    /// Each command an option, and holding them (the getting rules' decision without them): one
    /// of them takes away what another part counts.
    OrHold(Vec<Command>),
}

/// One of the player's Pokémon in play: its bottom card, its top card, whether Active.
pub(super) struct InPlay<'s> {
    pub(super) bottom: Id,
    pub(super) top: &'s Card,
    pub(super) top_print: &'s str,
    pub(super) active: bool,
}

impl Rules<'_, '_> {
    /// Whether a way of any of the goal's alternatives may read the card (its X, Rare Candy for
    /// a Rare Candy put, a switching card or the retreat's Energy for a move, the Energy its
    /// attack needs, its In hand needs): for the discard choice's order.
    pub(super) fn board_ways_name(&self, print: &str, card: &Card) -> bool {
        let Some(board) = self.board.as_ref() else {
            return false;
        };
        let named = |group: &CardGroup| super::super::reach::names(group, print, card);
        board.alternatives.iter().any(|alternative| {
            alternative.hand.iter().any(|need| named(need.cards))
                || alternative.stadium.is_some_and(named)
                || alternative.wanted.iter().any(|way| {
                    named(&way.x)
                        || (way.put == Put::Candy && named(&board.cards.candy))
                        || ((way.moved == Move::Switch || (way.can_attack() && way.moved == Move::Retreat))
                            && named(&board.cards.switch))
                        || (way.moved == Move::Retreat && named(&board.cards.energy))
                        || way.energy.iter().any(named)
                })
        })
    }

    /// The wanted Pokémon of the alternative the line being worked out goes for, each with its
    /// way; none when the goal has no piece on the board.
    pub(super) fn wanted(&self) -> &[Wanted] {
        self.board
            .as_ref()
            .and_then(|board| board.alternatives.get(self.alternative.get()))
            .map_or(&[], |alternative| &alternative.wanted)
    }

    /// The Stadium the line's alternative wants in play, if any (`docs/solver.md`, "A Stadium
    /// in play").
    pub(super) fn stadium_wanted(&self) -> Option<&CardGroup> {
        self.board
            .as_ref()
            .and_then(|board| board.alternatives.get(self.alternative.get()))
            .and_then(|alternative| alternative.stadium)
    }

    /// Whether a Stadium of the group is in play, whoever played it (as the goal check counts).
    pub(super) fn stadium_met(&self, s: &Session, group: &CardGroup) -> bool {
        let state = s.state();
        state
            .stadium
            .iter()
            .any(|&id| self.search.in_group(group, state, id))
    }

    /// Whether the Stadium piece has no way left: none of the group in play and the turn's
    /// Stadium play made, a fact no later play undoes.
    pub(super) fn stadium_dead(&self, s: &Session, group: &CardGroup) -> bool {
        !self.stadium_met(s, group)
            && stadium_played_this_turn(s.state(), self.search.cards, self.search.player)
    }

    /// The Stadium piece's way: playing a card of the group from the hand, when the engine
    /// allows it.
    fn stadium_play(&self, s: &Session, group: &CardGroup) -> Option<Command> {
        if self.stadium_met(s, group) {
            return None;
        }
        let state = s.state();
        let legal = self.legal(s);
        state.players[self.search.player as usize]
            .hand
            .iter()
            .copied()
            .find(|&id| {
                self.search.in_group(group, state, id) && legal.contains(&Command::PlayCard { card: id })
            })
            .map(|card| Command::PlayCard { card })
    }

    /// The Stadium the way's alternative wants in play, if any. A turning-off Stadium is then
    /// never played for the way: it would replace the goal's Stadium, or take the turn's
    /// Stadium play the goal's needs (a line that plays it is 0%, a certain cut).
    pub(super) fn stadium_part(&self, way: &Wanted) -> Option<&CardGroup> {
        self.board
            .iter()
            .flat_map(|b| &b.alternatives)
            .find(|a| a.wanted.iter().any(|w| std::ptr::eq(w, way)))
            .and_then(|a| a.stadium)
    }

    /// Whether the way's alternative wants the Stadium in play: nothing replaces it, so no
    /// other Stadium lowers a cost.
    pub(super) fn keeps_stadium(&self, s: &Session, way: &Wanted) -> bool {
        self.stadium_part(way).is_some_and(|g| self.stadium_met(s, g))
    }

    /// What the line's alternative needs now: its In hand needs, and its way's cards still
    /// wanted in the hand, read from the board. With no piece on the board, `needs` as given.
    pub(super) fn needs_now<'a>(&'a self, s: &Session, needs: &[Need<'a>]) -> Vec<Need<'a>> {
        let Some(board) = self.board.as_ref() else {
            return needs.to_vec();
        };
        let Some(alternative) = board.alternatives.get(self.alternative.get()) else {
            return needs.to_vec();
        };
        let mut out = alternative.hand.clone();
        if let Some(group) = alternative.stadium
            && !self.stadium_met(s, group)
        {
            out.push(Need {
                cards: group,
                count: 1,
            });
        }
        // The copies of an In play part of N each need a card of their own (X, and Rare Candy
        // for a Rare Candy put): one need of as many. Where in `out` each copy's need is.
        let mut of_copies: Vec<(&Wanted, usize)> = Vec::new();
        for way in &alternative.wanted {
            let mut own = Vec::new();
            self.wanted_needs(s, way, &mut own);
            for need in own {
                let own_card =
                    std::ptr::eq(need.cards, &way.x) || std::ptr::eq(need.cards, &board.cards.candy);
                let earlier = of_copies
                    .iter()
                    .find(|(w, at)| own_card && w.copies(way) && *out[*at].cards == *need.cards)
                    .map(|&(_, at)| at);
                match earlier {
                    Some(at) => out[at].count += need.count,
                    None => {
                        if own_card && way.count > 1 {
                            of_copies.push((way, out.len()));
                        }
                        out.push(need);
                    }
                }
            }
        }
        out
    }

    /// What one wanted Pokémon's way still wants in the hand, read from the board.
    fn wanted_needs<'a>(&'a self, s: &Session, way: &'a Wanted, out: &mut Vec<Need<'a>>) {
        let Some(board) = self.board.as_ref() else {
            return;
        };
        if self.x_placed(s, way).is_none() {
            out.push(Need {
                cards: &way.x,
                count: 1,
            });
            if way.put == Put::Candy {
                out.push(Need {
                    cards: &board.cards.candy,
                    count: 1,
                });
            }
        }
        if way.place == Place::Active && !self.x_active(s, way) {
            match way.moved {
                Move::Switch => out.push(Need {
                    cards: &board.cards.switch,
                    count: 1,
                }),
                Move::Retreat if self.retreat_short(s) == Some(1) => out.push(Need {
                    cards: &board.cards.energy,
                    count: 1,
                }),
                _ => {}
            }
        }
        if way.has_energy() {
            // X stopped in the Active Spot, to be switched out and retreated back.
            if way.can_attack()
                && way.moved == Move::Retreat
                && self.x_active(s, way)
                && self.x_stopped_active(s, way)
            {
                out.push(Need {
                    cards: &board.cards.switch,
                    count: 1,
                });
            }
            if let Some(group) = self.energy_need(s, way) {
                out.push(Need {
                    cards: group,
                    count: 1,
                });
            } else if !self
                .in_play(s)
                .iter()
                .any(|pk| self.is_x(way, pk.top_print, pk.top))
                && !energy_attached_this_turn(s.state(), self.search.player)
                && let Some(group) = way.energy.first()
            {
                // No X in play yet: the Energy the attachment will put onto it, its first symbol's,
                // so a card held for it is kept and one discarded is found again.
                out.push(Need {
                    cards: group,
                    count: 1,
                });
            }
        }
    }

    /// The Energy piece's need: while the attachment is unused and X is short, the group of the
    /// first symbol an Energy card of the decklist would pay, one in the hand first.
    fn energy_need<'a>(&self, s: &Session, way: &'a Wanted) -> Option<&'a CardGroup> {
        if energy_attached_this_turn(s.state(), self.search.player) {
            return None;
        }
        let (x, cost) = self.target_x(s, way)?;
        let short = self.short(s, x, &cost, &[]);
        if short == 0 || short == u32::MAX {
            return None;
        }
        let state = s.state();
        let fills = |print: &str| {
            self.search
                .cards
                .of_print(print)
                .is_some_and(|card| self.short(s, x, &cost, &[card]) < short)
        };
        let filling: Vec<&CardGroup> = way
            .energy
            .iter()
            .filter(|g| g.prints.iter().any(|p| fills(p)))
            .collect();
        let in_hand = |g: &CardGroup| {
            state.players[self.search.player as usize].hand.iter().any(|&id| {
                state
                    .print_of(id)
                    .is_some_and(|p| g.prints.iter().any(|q| q == p) && fills(p))
            })
        };
        filling
            .iter()
            .find(|g| in_hand(g))
            .or_else(|| filling.first())
            .copied()
    }

    pub(super) fn in_play<'s>(&self, s: &'s Session) -> Vec<InPlay<'s>> {
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        me.active
            .iter()
            .map(|pk| (pk, true))
            .chain(me.bench.iter().map(|pk| (pk, false)))
            .filter_map(|(pk, active)| {
                let top = *pk.stack.last()?;
                Some(InPlay {
                    bottom: pk.stack[0],
                    top: s.card(top)?,
                    top_print: state.print_of(top)?,
                    active,
                })
            })
            .collect()
    }

    /// Whether the card can be X (with the attacks, for Can attack parts).
    pub(super) fn is_x(&self, way: &Wanted, print: &str, card: &Card) -> bool {
        card.kind == Kind::Pokemon
            && super::names(&way.x, print, card)
            && way
                .attacks
                .iter()
                .all(|attack| card.attacks.iter().any(|a| a.name == *attack))
    }

    /// What the Energy piece asks of X with this top card: each attack's cost by its position
    /// on the card, then each Energy attached part's units; none when the card lacks an attack.
    pub(super) fn cost_of(way: &Wanted, top: &Card) -> Option<Cost> {
        let mut asks = Vec::new();
        for attack in &way.attacks {
            asks.push(Ask::Attack(
                top.attacks.iter().position(|a| a.name == *attack)? as u8
            ));
        }
        asks.extend(way.units.iter().copied());
        Some(Cost(asks))
    }

    /// Whether X may be here: a Bench part's X on the Bench, a Stay way's in the Active Spot.
    pub(super) fn place_allows(way: &Wanted, active: bool) -> bool {
        match (way.place, way.moved) {
            (Place::Bench, _) => !active,
            (_, Move::Stay) => active,
            _ => true,
        }
    }

    /// An X in play where the way wants it (the In play piece met): its bottom card. A copy of
    /// an In play part of N takes the `copy + 1`th, the Active first, then the Bench in order.
    pub(super) fn x_placed(&self, s: &Session, way: &Wanted) -> Option<Id> {
        self.in_play(s)
            .into_iter()
            .filter(|pk| self.is_x(way, pk.top_print, pk.top) && Self::place_allows(way, pk.active))
            .nth(way.copy as usize)
            .map(|pk| pk.bottom)
    }

    /// Whether the way's X is the Active Pokémon. For a Can attack part's switch and retreat
    /// ways, the copy the way takes (`target_x`): another X Active doesn't count.
    pub(super) fn x_active(&self, s: &Session, way: &Wanted) -> bool {
        if way.can_attack() && matches!(way.moved, Move::Switch | Move::Retreat) {
            let active = s.state().players[self.search.player as usize]
                .active
                .as_ref()
                .map(|pk| pk.stack[0]);
            return self.target_x(s, way).is_some_and(|(x, _)| Some(x) == active);
        }
        self.in_play(s)
            .iter()
            .any(|pk| pk.active && self.is_x(way, pk.top_print, pk.top))
    }

    /// The X the Energy piece is for, with what the piece asks of it (`docs/solver.md`, "Which
    /// copy"). For an attack, the way decides: the stay way takes the Active one; the switch and
    /// retreat ways the one on the Bench short of the fewest units (the first of equals), even
    /// when another is Active, until the Active is switched this turn (then the X moved in), or
    /// the Active one when no X is on the Bench. For an Energy attached part the one short of
    /// the fewest units.
    pub(super) fn target_x(&self, s: &Session, way: &Wanted) -> Option<(Id, Cost)> {
        if !way.has_energy() {
            return None;
        }
        let xs: Vec<(Id, Cost, bool)> = self
            .in_play(s)
            .into_iter()
            .filter(|pk| self.is_x(way, pk.top_print, pk.top))
            .filter_map(|pk| Some((pk.bottom, Self::cost_of(way, pk.top)?, pk.active)))
            .collect();
        if !way.can_attack() {
            return xs
                .into_iter()
                .min_by_key(|(x, cost, _)| self.short(s, *x, cost, &[]))
                .map(|(x, cost, _)| (x, cost));
        }
        let active = xs
            .iter()
            .find(|(_, _, active)| *active)
            .map(|(x, p, _)| (*x, p.clone()));
        let benched = xs
            .iter()
            .filter(|(_, _, active)| !*active)
            .min_by_key(|(x, p, _)| self.short(s, *x, p, &[]))
            .map(|(x, p, _)| (*x, p.clone()));
        match way.moved {
            Move::Stay => active,
            Move::Switch | Move::Retreat if !active_switched_this_turn(s.state(), self.search.player) => {
                benched.or(active)
            }
            _ => active.or(benched),
        }
    }

    /// The units of Energy X is short of for its Energy piece, with `more` attached too.
    pub(super) fn short(&self, s: &Session, x: Id, cost: &Cost, more: &[&Card]) -> u32 {
        cost.short(s, self.search.player, x, more)
    }

    /// Whether something stops X's attack: Asleep or Paralyzed in the Active Spot, or a
    /// lockout on the attack.
    pub(super) fn stopped(&self, s: &Session, way: &Wanted, x: Id) -> bool {
        if !way.can_attack() {
            return false;
        }
        let lockouts = s.lockouts(self.search.player);
        self.condition(s, x) || way.attacks.iter().any(|attack| lockouts.attack_locked(x, attack))
    }

    /// Whether X is the Active Pokémon and Asleep or Paralyzed.
    fn condition(&self, s: &Session, x: Id) -> bool {
        s.state().players[self.search.player as usize]
            .active
            .as_ref()
            .is_some_and(|pk| {
                pk.stack[0] == x
                    && matches!(
                        pk.conditions.rotation,
                        Some(ConditionKind::Asleep | ConditionKind::Paralyzed)
                    )
            })
    }

    /// Whether X is the Active Pokémon and something stops its attack.
    pub(super) fn x_stopped_active(&self, s: &Session, way: &Wanted) -> bool {
        self.in_play(s)
            .iter()
            .find(|pk| pk.active && self.is_x(way, pk.top_print, pk.top))
            .is_some_and(|pk| self.stopped(s, way, pk.bottom))
    }

    /// Whether a card of the decklist the player can still use this turn attaches Energy by
    /// its effect (a Trainer or an Ability).
    pub(super) fn accelerates(&self, s: &Session) -> bool {
        let state = s.state();
        let supporter_played = supporter_played_this_turn(state, self.search.cards, self.search.player);
        s.record().start.players[self.search.player as usize]
            .deck
            .contents
            .iter()
            .flatten()
            .any(|(print, _)| {
                self.search.cards.of_print(print).is_some_and(|card| {
                    (!card.is_supporter() || !supporter_played) && attaches(card).is_some()
                })
            })
    }

    /// Whether a Basic X can still be benched this turn: the Bench has room, or a card seen
    /// (the decklist, as the other dead-way facts read it) can make room by taking one of the
    /// player's Pokémon out of play. Read by the dead-way check and the In play piece's no-way
    /// alike. A Stadium that raises the Bench limit would count too; the engine has none yet
    /// (`bench_limit`).
    pub(super) fn basic_benchable(&self, s: &Session) -> bool {
        let state = s.state();
        let player = self.search.player;
        if state.players[player as usize].bench.len() < crate::game::queries::bench_limit(state, player) {
            return true;
        }
        let Some(list) = &s.record().start.players[player as usize].deck.contents else {
            return true;
        };
        list.iter()
            .any(|(print, _)| self.search.cards.of_print(print).is_some_and(makes_bench_room))
    }

    /// The units of Energy the Active is short of for its Retreat Cost; `None` once the turn's
    /// retreat is made.
    pub(super) fn retreat_short(&self, s: &Session) -> Option<u32> {
        let state = s.state();
        let player = self.search.player;
        if retreated_this_turn(state, player) {
            return None;
        }
        let me = &state.players[player as usize];
        let pk = me.active.as_ref()?;
        let holder = s.card(*pk.stack.last()?)?;
        let units: u32 = pk
            .attached
            .iter()
            .filter_map(|&id| s.card(id))
            .map(|card| cards::energy_provided(card, holder).len() as u32)
            .sum();
        Some(continuous::retreat_cost(s, player).saturating_sub(units))
    }

    /// The board rules at one of the player's decisions: the plays toward the way's pieces the
    /// engine allows now. One is played; several (which Pokémon to evolve, which card to
    /// bench, which use of the attachment) are each an option, valued. None: the getting rules
    /// go on.
    pub(super) fn board_play(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
    ) -> Result<Option<BoardPlay>, SolveError> {
        let wanted = self.wanted();
        let stadium = self.stadium_wanted();
        if wanted.iter().any(|way| self.dead(s, way))
            || stadium.is_some_and(|group| self.stadium_dead(s, group))
            || !self.competing(s, wanted).is_empty()
        {
            return Ok(Some(BoardPlay::Decided(Decision::End)));
        }
        for way in wanted {
            if way.can_attack()
                && way.moved != Move::Stay
                && self.x_placed(s, way).is_some()
                && self.x_active(s, way)
                && self.x_stopped_active(s, way)
                && let Some(decision) = self.switch_outs(s, needs, kept, way)?
            {
                return Ok(Some(BoardPlay::Decided(decision)));
            }
        }
        let lists: Vec<Vec<Command>> = wanted
            .iter()
            .map(|way| self.board_commands(s, way, needs))
            .collect();
        // The Stadium piece's play takes the turn's Stadium play, which no other board play
        // wants (`stadium_part`): made at once.
        if let Some(play) = stadium.and_then(|group| self.stadium_play(s, group)) {
            return Ok(Some(BoardPlay::Decided(Decision::Play(play))));
        }
        let several = wanted.len() > 1;
        if several {
            // The turn's attachment is contested when the plays put it onto two Pokémon (two
            // wanted Pokémon short of Energy, or one and the Active's retreat).
            let mut onto: Vec<Id> = Vec::new();
            for command in lists.iter().flatten() {
                if let Command::AttachEnergy { onto: to, .. } = command
                    && !onto.contains(to)
                {
                    onto.push(*to);
                }
            }
            let attach_contested =
                |command: &Command| matches!(command, Command::AttachEnergy { .. }) && onto.len() > 1;
            // Several wanted Pokémon (`docs/solver.md`, "Shared limits"): a wanted Pokémon's one
            // play that takes no contested limit and nothing another part counts is made at once.
            for list in &lists {
                if let [command] = &list[..]
                    && !attach_contested(command)
                    && !self.bench_contested(s, command)
                    && !self.takes_away(s, command)
                {
                    return Ok(Some(BoardPlay::Decided(Decision::Play(command.clone()))));
                }
            }
        }
        let mut commands: Vec<Command> = Vec::new();
        for list in lists {
            // A play toward two wanted Pokémon once.
            let before = commands.len();
            for command in list {
                if !commands[..before].contains(&command) {
                    commands.push(command);
                }
            }
        }
        // A play that takes away what another part counts is an option beside holding it. So
        // is a Stadium way's play while another Stadium way may come with a shuffle-and-draw
        // Supporter: the turn's Stadium play kept for it (#127).
        if (several && commands.iter().any(|c| self.takes_away(s, c)))
            || commands.iter().any(|c| self.stadium_play_kept_for_another(s, c))
        {
            return Ok(Some(BoardPlay::OrHold(commands)));
        }
        Ok(match commands.len() {
            0 => None,
            1 => Some(BoardPlay::Decided(Decision::Play(commands[0].clone()))),
            _ => Some(BoardPlay::Decided(self.best_option(
                s,
                needs,
                kept,
                "",
                commands.into_iter().map(Step::Command),
            )?)),
        })
    }

    /// Whether the command plays a Stadium from the hand while another Stadium way, of another
    /// name, is left in the deck (`PiecesTracked::stadium_ways`) and a shuffle-and-draw
    /// Supporter in the hand can still be played: then keeping the turn's Stadium play for the
    /// one the draw may bring is valued too (#127, `docs/solver.md`, rule 3).
    fn stadium_play_kept_for_another(&self, s: &Session, command: &Command) -> bool {
        let Command::PlayCard { card } = *command else {
            return false;
        };
        let Some(stadium) = s.card(card).filter(|c| c.is_stadium()) else {
            return false;
        };
        let state = s.state();
        let player = self.search.player;
        let cards = self.search.cards;
        if supporter_played_this_turn(state, cards, player) {
            return false;
        }
        let shuffles = state.players[player as usize].hand.iter().any(|&id| {
            state
                .print_of(id)
                .is_some_and(|print| super::super::thin::draw_range(cards, state, player, print).is_some())
        });
        if !shuffles {
            return false;
        }
        let ways = self.pieces_tracked(s).stadium_ways;
        super::known_deck(s, player).iter().any(|(print, n)| {
            *n > 0
                && ways.contains(print)
                && cards
                    .of_print(print)
                    .is_some_and(|other| other.is_stadium() && other.name != stadium.name)
        })
    }

    /// Whether the goal has no way left once the command is played (a costly thin, #121): a
    /// way of the line's alternative dead, its Stadium piece dead, or its wanted Pokémon
    /// competing for what the turn can give, as `board_play` ends the line. Never for a goal in
    /// the hand: a thin spends nothing it names. A play that doesn't come back to the player's
    /// commands leaves ways as far as this reads.
    pub(super) fn no_way_after(&self, s: &Session, command: &Command) -> bool {
        if self.board.is_none() {
            return false;
        }
        let Some(after) = self.played_out(s, command) else {
            return false;
        };
        let wanted = self.wanted();
        wanted.iter().any(|way| self.dead(&after, way))
            || self
                .stadium_wanted()
                .is_some_and(|group| self.stadium_dead(&after, group))
            || !self.competing(&after, wanted).is_empty()
    }

    /// Whether the command benches a Basic while the Bench is short: fewer places than the
    /// wanted Pokémon not in play yet that a Basic of the decklist could be, benched.
    fn bench_contested(&self, s: &Session, command: &Command) -> bool {
        if !matches!(command, Command::PlayBasic { .. }) {
            return false;
        }
        let state = s.state();
        let player = self.search.player;
        let free = crate::game::queries::bench_limit(state, player)
            .saturating_sub(state.players[player as usize].bench.len());
        let decklist = s.record().start.players[player as usize]
            .deck
            .contents
            .clone()
            .unwrap_or_default();
        let benching = self
            .wanted()
            .iter()
            .filter(|way| {
                way.put == Put::Plain
                    && way.moved != Move::Stay
                    && self.x_placed(s, way).is_none()
                    && decklist.iter().any(|(print, _)| {
                        self.search
                            .cards
                            .of_print(print)
                            .is_some_and(|card| card.is_basic_pokemon() && self.is_x(way, print, card))
                    })
            })
            .count();
        free < benching
    }

    /// The pieces that compete for what the turn can give (`docs/solver.md`, "Shared limits"),
    /// when there aren't enough for all of them though each alone has a way: the wanted
    /// Pokémon short of Energy with one attachment (`short_together`), or the ones needing a
    /// Bench place each with too few places (`bench_together`). Empty when none compete so.
    /// Each a fact no later play undoes.
    pub(super) fn competing<'w>(&self, s: &Session, wanted: &'w [Wanted]) -> Vec<(&'w Wanted, Piece)> {
        let short = self.short_together(s, wanted);
        if !short.is_empty() {
            return short;
        }
        self.bench_together(s, wanted)
    }

    /// The pieces short together of more Energy than the turn can give: with nothing that
    /// accelerates and no Stadium in play that another could replace, the one attachment fills
    /// one Pokémon, so two Pokémon short of Energy (a wanted Pokémon in play short for its
    /// Energy piece, or the Active short for the retreat a Can attack part's retreat way takes,
    /// that way's Active piece) leave no way, though each alone has one. Each shortage only
    /// falls by an attachment: a fact no later play undoes.
    fn short_together<'w>(&self, s: &Session, wanted: &'w [Wanted]) -> Vec<(&'w Wanted, Piece)> {
        if wanted.len() < 2 || energy_attached_this_turn(s.state(), self.search.player) {
            return Vec::new();
        }
        let stadium_may = !s.state().stadium.is_empty()
            && wanted
                .iter()
                .any(|way| way.can_attack() && !self.keeps_stadium(s, way));
        if stadium_may || self.accelerates(s) {
            return Vec::new();
        }
        let mut short: Vec<(Id, &Wanted, Piece)> = Vec::new();
        let mut add = |id: Id, way: &'w Wanted, piece: Piece| {
            if !short.iter().any(|(old, _, _)| *old == id) {
                short.push((id, way, piece));
            }
        };
        for way in wanted {
            if let Some((x, cost)) = self.target_x(s, way) {
                let units = self.short(s, x, &cost, &[]);
                if units > 0 {
                    add(x, way, Piece::Energy { units });
                }
            }
            if way.can_attack()
                && way.place == Place::Active
                && way.moved == Move::Retreat
                && !self.x_active(s, way)
                && let Some(1..) = self.retreat_short(s)
                && let Some(active) = s.state().players[self.search.player as usize].active.as_ref()
            {
                add(active.stack[0], way, Piece::Active);
            }
        }
        if short.len() < 2 {
            return Vec::new();
        }
        short.into_iter().map(|(_, way, piece)| (way, piece)).collect()
    }

    /// The In play pieces that each need a Bench place of their own, when there are more of them
    /// than free places and no card of the decklist makes room: a wanted Pokémon not in play
    /// whose only way into play is benching a Basic X (nothing in play it can evolve from now).
    /// Wanted Pokémon one card could be both are left out, as the goal may count one Pokémon for
    /// both. The Bench only fills up this turn but by a card that makes room: a fact no later play
    /// undoes.
    fn bench_together<'w>(&self, s: &Session, wanted: &'w [Wanted]) -> Vec<(&'w Wanted, Piece)> {
        if wanted.len() < 2 {
            return Vec::new();
        }
        let state = s.state();
        let player = self.search.player;
        let cards = self.search.cards;
        let decklist = s.record().start.players[player as usize]
            .deck
            .contents
            .clone()
            .unwrap_or_default();
        if decklist
            .iter()
            .any(|(print, _)| cards.of_print(print).is_some_and(makes_bench_room))
        {
            return Vec::new();
        }
        let in_play = self.in_play(s);
        let basics = |way: &Wanted| -> Vec<&str> {
            decklist
                .iter()
                .filter(|(print, _)| {
                    cards
                        .of_print(print)
                        .is_some_and(|card| card.is_basic_pokemon() && self.is_x(way, print, card))
                })
                .map(|(print, _)| print.as_str())
                .collect()
        };
        let needing: Vec<&Wanted> = wanted
            .iter()
            .filter(|way| {
                way.put == Put::Plain
                    && way.moved != Move::Stay
                    && self.x_placed(s, way).is_none()
                    && !in_play.iter().any(|pk| {
                        (way.place == Place::Bench && pk.active && self.is_x(way, pk.top_print, pk.top))
                            || (Self::place_allows(way, pk.active)
                                && s.can_evolve_now(pk.bottom)
                                && decklist.iter().any(|(print, _)| {
                                    cards.of_print(print).is_some_and(|c| {
                                        self.is_x(way, print, c)
                                            && c.evolves_from.as_deref() == Some(pk.top.name.as_str())
                                    })
                                }))
                    })
                    && !basics(way).is_empty()
            })
            .collect();
        let shared = needing.iter().enumerate().any(|(i, a)| {
            let of_a = basics(a);
            needing[i + 1..]
                .iter()
                .any(|b| !a.copies(b) && basics(b).iter().any(|print| of_a.contains(print)))
        });
        let free = crate::game::queries::bench_limit(state, player)
            .saturating_sub(state.players[player as usize].bench.len());
        if shared || needing.len() <= free {
            return Vec::new();
        }
        needing
            .into_iter()
            .map(|way| {
                (
                    way,
                    Piece::InPlay {
                        count: way.count,
                        more: false,
                    },
                )
            })
            .collect()
    }

    /// Whether the command takes away what a part counts (`docs/solver.md`, "A play that takes
    /// away what another part counts"): a wanted Pokémon met before it isn't after it (evolving
    /// the Riolu that "Riolu in play" counts). A play the board rules can't follow to the next
    /// command counts as one.
    fn takes_away(&self, s: &Session, command: &Command) -> bool {
        let Some(after) = self.played_out(s, command) else {
            return true;
        };
        self.wanted()
            .iter()
            .any(|way| self.met(s, way) && !self.met(&after, way))
    }

    /// Whether the wanted Pokémon's pieces are met: X in play where the way wants it, Active
    /// when it must be, with the Energy asked of it.
    fn met(&self, s: &Session, way: &Wanted) -> bool {
        self.x_placed(s, way).is_some()
            && (way.place != Place::Active || self.x_active(s, way))
            && (!way.has_energy()
                || self
                    .target_x(s, way)
                    .is_some_and(|(x, cost)| self.short(s, x, &cost, &[]) == 0))
    }

    /// The session after a board play, its choices answered as the board rules answer them;
    /// none when it doesn't come back to the player's commands (a chance on the way).
    fn played_out<'c>(&self, s: &Session<'c>, command: &Command) -> Option<Session<'c>> {
        let to = self.switch_out_to.get();
        let out = self.play_through(s, command);
        self.switch_out_to.set(to);
        out
    }

    fn play_through<'c>(&self, s: &Session<'c>, command: &Command) -> Option<Session<'c>> {
        let playing = self.name_of(s, command);
        let mut at = s.clone();
        at.submit(command.clone()).ok()?;
        loop {
            match at.pause().clone() {
                Pause::Choice(choice) if choice.player == self.search.player => {
                    let picks = self.board_answer(&at, &choice, &playing).unwrap_or_else(|| {
                        match choice.only.first() {
                            Some(only) => only.clone(),
                            None => choice.options.iter().take(choice.min as usize).cloned().collect(),
                        }
                    });
                    at.answer(&picks).ok()?;
                }
                Pause::Commands(p) if p == self.search.player => return Some(at),
                _ => return None,
            }
        }
    }

    /// Whether the way has no way left: X can't be put where it wants it (nothing in play it
    /// can evolve now, no room for a Basic X, an Active that can't become X for a Stay way),
    /// the Active can't retreat this turn, a Stay way's X is locked out of its attack (only
    /// moving to the Bench ends it), or X is short of more Energy than the turn can still give
    /// it (the attachment used or one card too few, nothing that accelerates, no Stadium in
    /// play that another could replace). Read from the board, the turn's facts and the
    /// decklist: each a fact no later play undoes.
    fn dead(&self, s: &Session, way: &Wanted) -> bool {
        if spot_taken(way) {
            return true;
        }
        let state = s.state();
        let player = self.search.player;
        if way.copy >= way.room(crate::game::queries::bench_limit(state, player)) {
            return true;
        }
        let cards = self.search.cards;
        let decklist = s.record().start.players[player as usize]
            .deck
            .contents
            .clone()
            .unwrap_or_default();
        let xs: Vec<&Card> = decklist
            .iter()
            .filter_map(|(print, _)| cards.of_print(print).filter(|card| self.is_x(way, print, card)))
            .collect();
        if self.x_placed(s, way).is_none() {
            let in_play = self.in_play(s);
            // A Bench part's X Active: a switch can move it to the Bench.
            let switched_out = way.place == Place::Bench
                && in_play
                    .iter()
                    .any(|pk| pk.active && self.is_x(way, pk.top_print, pk.top));
            let can_put = switched_out
                || match way.put {
                    Put::Plain => {
                        (way.moved != Move::Stay
                            && xs.iter().any(|c| c.is_basic_pokemon())
                            && self.basic_benchable(s))
                            || in_play.iter().any(|pk| {
                                Self::place_allows(way, pk.active)
                                    && s.can_evolve_now(pk.bottom)
                                    && xs
                                        .iter()
                                        .any(|c| c.evolves_from.as_deref() == Some(pk.top.name.as_str()))
                            })
                    }
                    Put::Candy => in_play.iter().any(|pk| {
                        Self::place_allows(way, pk.active)
                            && pk.top.is_basic_pokemon()
                            && s.can_evolve_now(pk.bottom)
                            && xs
                                .iter()
                                .any(|c| crate::engine::skips_stage_1(cards, c, &pk.top.name))
                    }),
                };
            if !can_put {
                return true;
            }
        }
        if way.has_energy() {
            if way.moved == Move::Stay
                && let Some(x) = self.x_placed(s, way)
                && way
                    .attacks
                    .iter()
                    .any(|attack| s.lockouts(player).attack_locked(x, attack))
            {
                return true;
            }
            if let Some((x, cost)) = self.target_x(s, way) {
                let short = self.short(s, x, &cost, &[]);
                // Another Stadium may lower an attack's cost (Nighttime Mine replaced), unless
                // the goal wants the one in play, the turn's Stadium play is made, or no other
                // Stadium is left in the hand or the deck (#127).
                let stadium_may = way.can_attack()
                    && !state.stadium.is_empty()
                    && !self.keeps_stadium(s, way)
                    && !stadium_played_this_turn(state, cards, player)
                    && self.another_stadium_left(s);
                if short > 0 && !stadium_may && !self.accelerates(s) {
                    let most = if energy_attached_this_turn(state, player) {
                        0
                    } else {
                        decklist
                            .iter()
                            .filter_map(|(print, _)| cards.of_print(print))
                            .filter(|card| card.kind == Kind::Energy)
                            .map(|card| short.saturating_sub(self.short(s, x, &cost, &[card])))
                            .max()
                            .unwrap_or(0)
                    };
                    if short > most {
                        return true;
                    }
                }
            }
        }
        if way.place == Place::Active && way.moved == Move::Retreat && !self.x_active(s, way) {
            return match self.retreat_short(s) {
                None => true,
                Some(0) => false,
                Some(short) => {
                    let holder = state.players[player as usize]
                        .active
                        .as_ref()
                        .and_then(|pk| s.card(*pk.stack.last()?));
                    energy_attached_this_turn(state, player)
                        || !holder.is_some_and(|holder| {
                            decklist.iter().any(|(print, _)| {
                                cards.of_print(print).is_some_and(|card| {
                                    card.kind == Kind::Energy
                                        && cards::attach_script(card).is_none()
                                        && cards::energy_provided(card, holder).len() as u32 >= short
                                })
                            })
                        })
                }
            };
        }
        false
    }

    /// The plays toward the way's pieces, in order: X into play; a play that turns off what
    /// blocks a piece (Can attack); an effect that attaches Energy onto X; X into the Active
    /// Spot; the uses of the turn's attachment.
    fn board_commands(&self, s: &Session, way: &Wanted, needs: &[Need]) -> Vec<Command> {
        let state = s.state();
        let legal = self.legal(s);
        let hand = &state.players[self.search.player as usize].hand;
        let card_of = |id: Id| Some((state.print_of(id)?, s.card(id)?));
        let mut commands: Vec<Command> = Vec::new();
        let mut seen: Vec<(Print, Print, bool)> = Vec::new();
        if self.x_placed(s, way).is_none() {
            let in_play = self.in_play(s);
            match way.put {
                Put::Plain => {
                    for &id in hand {
                        let Some((print, card)) = card_of(id) else {
                            continue;
                        };
                        if !self.is_x(way, print, card) {
                            continue;
                        }
                        let bench = Command::PlayBasic { card: id };
                        let key = (print.to_string(), String::new(), false);
                        // Benched, X isn't Active: not for a Stay way.
                        if way.moved != Move::Stay && legal.contains(&bench) && !seen.contains(&key) {
                            seen.push(key);
                            commands.push(bench);
                        }
                        for pk in &in_play {
                            if !Self::place_allows(way, pk.active) {
                                continue;
                            }
                            let evolve = Command::Evolve {
                                card: id,
                                onto: pk.bottom,
                            };
                            let key = (print.to_string(), pk.top_print.to_string(), pk.active);
                            if legal.contains(&evolve) && !seen.contains(&key) {
                                seen.push(key);
                                commands.push(evolve);
                            }
                        }
                    }
                    if commands.is_empty() && way.moved != Move::Stay {
                        commands = self.room_plays(s, way);
                    }
                }
                Put::Candy => {
                    let stage_2 = hand.iter().any(|&id| {
                        card_of(id).is_some_and(|(print, card)| {
                            self.is_x(way, print, card)
                                && in_play.iter().any(|pk| {
                                    Self::place_allows(way, pk.active)
                                        && pk.top.is_basic_pokemon()
                                        && s.can_evolve_now(pk.bottom)
                                        && crate::engine::skips_stage_1(self.search.cards, card, &pk.top.name)
                                })
                        })
                    });
                    let candy = hand.iter().copied().find(|&id| {
                        card_of(id).is_some_and(|(_, card)| rare_candy(card))
                            && legal.contains(&Command::PlayCard { card: id })
                    });
                    if let (true, Some(card)) = (stage_2, candy) {
                        commands.push(Command::PlayCard { card });
                    }
                }
            }
            if !commands.is_empty() || way.place != Place::Active {
                return commands;
            }
        }
        if way.has_energy() {
            let off = if way.can_attack() {
                self.off_plays(s, way)
            } else {
                Vec::new()
            };
            if !off.is_empty() {
                return off;
            }
            if let Some(accelerate) = self.acceleration(s, way) {
                return vec![accelerate];
            }
        }
        if way.place != Place::Active {
            // An Energy attached part's Energy piece: the uses of the attachment.
            return if !way.units.is_empty() {
                self.attachment_uses(s, way, needs)
            } else {
                commands
            };
        }
        let x = self
            .in_play(s)
            .into_iter()
            .filter(|pk| !pk.active && self.is_x(way, pk.top_print, pk.top))
            .min_by_key(|pk| match self.target_x(s, way) {
                Some((target, _)) if target == pk.bottom => 0,
                _ => 1,
            })
            .map(|pk| pk.bottom);
        if !self.x_active(s, way) {
            match way.moved {
                Move::Switch => {
                    if x.is_some()
                        && let Some(card) = hand.iter().copied().find(|&id| {
                            card_of(id).is_some_and(|(_, card)| switching(card))
                                && legal.contains(&Command::PlayCard { card: id })
                        })
                    {
                        commands.push(Command::PlayCard { card });
                    }
                }
                Move::Retreat => {
                    if self.retreat_short(s) == Some(0)
                        && let Some(to) = x
                        && legal.contains(&Command::Retreat { to })
                    {
                        commands.push(Command::Retreat { to });
                    }
                }
                Move::None | Move::Stay => {}
            }
            if !commands.is_empty() {
                return commands;
            }
        }
        self.attachment_uses(s, way, needs)
    }

    /// The uses of the turn's attachment toward the pieces: each Energy card in the hand that
    /// fills a unit X is short of (one per units and attach trigger), and onto the Active when
    /// its retreat needs one more unit (made as soon as it can be: X in play or not, never held
    /// through a shuffle, `docs/solver.md`, "Board plays before a shuffle").
    /// Each drawing Ability whose cost only that Energy can pay (Lunar Cycle's discard) is one
    /// more option.
    fn attachment_uses(&self, s: &Session, way: &Wanted, needs: &[Need]) -> Vec<Command> {
        let state = s.state();
        let player = self.search.player;
        if energy_attached_this_turn(state, player) {
            return Vec::new();
        }
        let legal = self.legal(s);
        let me = &state.players[player as usize];
        let mut uses: Vec<Command> = Vec::new();
        if let Some((x, cost)) = self.target_x(s, way) {
            let short = self.short(s, x, &cost, &[]);
            let holder = me
                .active
                .iter()
                .chain(&me.bench)
                .find(|pk| pk.stack[0] == x)
                .and_then(|pk| s.card(*pk.stack.last()?));
            let mut classes: Vec<(Vec<cards::Unit>, Option<&str>)> = Vec::new();
            if short > 0
                && let Some(holder) = holder
            {
                for &id in &me.hand {
                    let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                        continue;
                    };
                    let command = Command::AttachEnergy { card: id, onto: x };
                    if card.kind != Kind::Energy
                        || self.short(s, x, &cost, &[card]) >= short
                        || !legal.contains(&command)
                    {
                        continue;
                    }
                    let class = (
                        cards::energy_provided(card, holder),
                        cards::attach_script(card).map(|_| print),
                    );
                    if !classes.contains(&class) {
                        classes.push(class);
                        uses.push(command);
                    }
                }
            }
        }
        // Onto the Active for its retreat: in every way toward the Active Spot when nothing else
        // uses the attachment (the pieces' draw groups count an Energy in the hand as the one
        // it takes), and beside X's uses for the retreat way.
        if way.place == Place::Active
            && (uses.is_empty() || way.moved == Move::Retreat)
            && !self.x_active(s, way)
            && let Some(short @ 1..) = self.retreat_short(s)
            && let (Some(active), Some(holder)) = (
                me.active.as_ref(),
                me.active.as_ref().and_then(|pk| s.card(*pk.stack.last()?)),
            )
        {
            let energy = me.hand.iter().copied().find(|&id| {
                s.card(id).is_some_and(|card| {
                    card.kind == Kind::Energy
                        && cards::attach_script(card).is_none()
                        && cards::energy_provided(card, holder).len() as u32 >= short
                }) && legal.contains(&Command::AttachEnergy {
                    card: id,
                    onto: active.stack[0],
                })
            });
            if let Some(card) = energy {
                uses.insert(
                    0,
                    Command::AttachEnergy {
                        card,
                        onto: active.stack[0],
                    },
                );
            }
        }
        if uses.is_empty() {
            return uses;
        }
        // A drawing Ability whose cost only the Energy wanted by the attachment can pay (Lunar
        // Cycle's discard): each is one more option.
        let without: Vec<Need> = needs
            .iter()
            .copied()
            .filter(|need| !way.energy.iter().any(|g| std::ptr::eq(g, need.cards)))
            .collect();
        let usable = self.drawing_abilities(s, needs);
        uses.extend(
            self.drawing_abilities(s, &without)
                .into_iter()
                .filter(|c| !matches!(c, Command::AttachEnergy { .. }) && !usable.contains(c)),
        );
        uses
    }

    /// An effect usable now that attaches Energy onto X while it is short (a Trainer in the
    /// hand or an Ability, `attaches`): the first the engine allows whose target filter passes
    /// X.
    fn acceleration(&self, s: &Session, way: &Wanted) -> Option<Command> {
        let (x, cost) = self.target_x(s, way)?;
        if self.short(s, x, &cost, &[]) == 0 {
            return None;
        }
        let state = s.state();
        let me = &state.players[self.search.player as usize];
        let top = me
            .active
            .iter()
            .chain(&me.bench)
            .find(|pk| pk.stack[0] == x)
            .and_then(|pk| s.card(*pk.stack.last()?))?;
        self.legal(s).into_iter().find(|command| {
            let card = match command {
                Command::PlayCard { card } => s.card(*card),
                Command::UseAbility { pokemon } => me
                    .active
                    .iter()
                    .chain(&me.bench)
                    .find(|pk| pk.stack[0] == *pokemon)
                    .and_then(|pk| s.card(*pk.stack.last()?)),
                _ => None,
            };
            card.and_then(attaches).is_some_and(|onto| onto.passes(top))
        })
    }

    /// With a Basic X in the hand and the Bench full, the plays the engine allows now that can
    /// make room (`makes_bench_room`): a card from the hand, or the Ability of a Benched
    /// Pokémon (an Active leaving play makes none). Each is an option, valued.
    fn room_plays(&self, s: &Session, way: &Wanted) -> Vec<Command> {
        let state = s.state();
        let player = self.search.player;
        let me = &state.players[player as usize];
        if me.bench.len() < crate::game::queries::bench_limit(state, player) {
            return Vec::new();
        }
        let basic_x = me.hand.iter().any(|&id| {
            state
                .print_of(id)
                .zip(s.card(id))
                .is_some_and(|(print, card)| card.is_basic_pokemon() && self.is_x(way, print, card))
        });
        if !basic_x {
            return Vec::new();
        }
        self.legal(s)
            .into_iter()
            .filter(|command| {
                let card = match command {
                    Command::PlayCard { card } => s.card(*card),
                    Command::UseAbility { pokemon } => me
                        .bench
                        .iter()
                        .find(|pk| pk.stack[0] == *pokemon)
                        .and_then(|pk| s.card(*pk.stack.last()?)),
                    _ => None,
                };
                card.is_some_and(makes_bench_room)
            })
            .collect()
    }

    /// The plays from the hand that turn off what blocks X's pieces (Nothing stops it, and an
    /// effect raising its cost or blocking a way's card), each kept only when the engine shows
    /// it turned something off and left no piece worse: a Stadium (alone, or with the
    /// attachment onto an Asleep or Paralyzed X after it: Festival Grounds), a card that
    /// discards Tools taking the opponent's (Tool Scrapper on their Genesect), and the
    /// attachment onto an Asleep or Paralyzed X with nothing attached.
    pub(super) fn off_plays(&self, s: &Session, way: &Wanted) -> Vec<Command> {
        let Some((x, cost)) = self.target_x(s, way) else {
            return Vec::new();
        };
        let state = s.state();
        let player = self.search.player;
        let legal = self.legal(s);
        let hand = &state.players[player as usize].hand;
        let mut out = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        // Never another Stadium than the goal's (`stadium_part`).
        let keeps = self.stadium_part(way).is_some();
        let energy_in_hand = |at: &Session| -> Vec<Id> {
            let state = at.state();
            let mut found: Vec<Id> = Vec::new();
            for &id in &state.players[player as usize].hand {
                if !found.iter().any(|&e| state.print_of(e) == state.print_of(id))
                    && at.card(id).is_some_and(|card| card.kind == Kind::Energy)
                {
                    found.push(id);
                }
            }
            found
        };
        let bare = |at: &Session| {
            self.condition(at, x)
                && !energy_attached_this_turn(at.state(), player)
                && at.state().players[player as usize]
                    .active
                    .as_ref()
                    .is_some_and(|pk| {
                        pk.attached
                            .iter()
                            .all(|&id| at.card(id).is_none_or(|c| c.kind != Kind::Energy))
                    })
        };
        for &id in hand {
            let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                continue;
            };
            let command = Command::PlayCard { card: id };
            if seen.contains(&print)
                || !legal.contains(&command)
                || !(card.is_stadium() || discards_tools(card))
                || (card.is_stadium() && keeps)
            {
                continue;
            }
            seen.push(print);
            let Some(at) = self.simulate(s, &command) else {
                continue;
            };
            let gains = self.gains(s, &at, way, x, &cost)
                || (card.is_stadium()
                    && bare(&at)
                    && energy_in_hand(&at).into_iter().any(|card| {
                        self.simulate(&at, &Command::AttachEnergy { card, onto: x })
                            .is_some_and(|after| self.gains(s, &after, way, x, &cost))
                    }));
            if gains {
                out.push(command);
            }
        }
        if out.is_empty() && bare(s) {
            for card in energy_in_hand(s) {
                let command = Command::AttachEnergy { card, onto: x };
                if legal.contains(&command)
                    && self
                        .simulate(s, &command)
                        .is_some_and(|after| self.stopped(s, way, x) && !self.stopped(&after, way, x))
                {
                    out.push(command);
                }
            }
        }
        out
    }

    /// Whether a play turned something off for X and left no piece worse: X no longer
    /// stopped, a unit less short, a cheaper retreat while X isn't Active, or a play of a
    /// way's card (or an Ability that draws, searches or attaches Energy) the engine refused
    /// before and allows after.
    fn gains(&self, before: &Session, after: &Session, way: &Wanted, x: Id, cost: &Cost) -> bool {
        let (was, is) = (self.stopped(before, way, x), self.stopped(after, way, x));
        let (short_was, short_is) = (self.short(before, x, cost, &[]), self.short(after, x, cost, &[]));
        if (is && !was) || short_is > short_was {
            return false;
        }
        let player = self.search.player;
        let active = self.x_active(after, way);
        let cheaper =
            !active && continuous::retreat_cost(after, player) < continuous::retreat_cost(before, player);
        (was && !is) || short_is < short_was || cheaper || self.unblocked(before, after)
    }

    /// Whether a play the engine refused at `before` is allowed at `after`: a card of the hand
    /// with a part in a way, or an Ability that draws, searches or attaches Energy.
    fn unblocked(&self, before: &Session, after: &Session) -> bool {
        let refused: Vec<Command> = before
            .legal_commands()
            .into_iter()
            .filter(|(_, verdict)| verdict.is_err())
            .map(|(command, _)| command)
            .collect();
        let me = &after.state().players[self.search.player as usize];
        after.legal_commands().into_iter().any(|(command, verdict)| {
            verdict.is_ok()
                && refused.contains(&command)
                && match &command {
                    Command::PlayCard { card } => after.card(*card).is_some_and(has_a_way),
                    Command::UseAbility { pokemon } => me
                        .active
                        .iter()
                        .chain(&me.bench)
                        .find(|pk| pk.stack[0] == *pokemon)
                        .and_then(|pk| after.card(*pk.stack.last()?))
                        .is_some_and(|card| {
                            drawing_ability(card).is_some()
                                || attaches(card).is_some()
                                || !deck_searches(card).is_empty()
                        }),
                    _ => false,
                }
        })
    }

    /// The session after the command, its choices answered as the board rules answer them
    /// (`off_choice`); none when the engine refuses it or doesn't come back to the player's
    /// commands.
    pub(super) fn simulate<'c>(&self, s: &Session<'c>, command: &Command) -> Option<Session<'c>> {
        let mut at = s.clone();
        let playing = super::command_card(command).and_then(|id| s.card(id)).cloned();
        at.submit(command.clone()).ok()?;
        loop {
            match at.pause().clone() {
                Pause::Choice(choice) if choice.player == self.search.player => {
                    let picks = playing
                        .as_ref()
                        .and_then(|card| self.off_choice(&at, &choice, card))
                        .unwrap_or_else(|| match choice.only.first() {
                            Some(only) => only.clone(),
                            None => choice.options.iter().take(choice.min as usize).cloned().collect(),
                        });
                    at.answer(&picks).ok()?;
                }
                Pause::Commands(p) if p == self.search.player => return Some(at),
                _ => return None,
            }
        }
    }

    /// A card that discards Tools takes every Tool on the opponent's Pokémon it may.
    fn off_choice(&self, s: &Session, choice: &crate::engine::Choice, card: &Card) -> Option<Vec<Pick>> {
        if choice.kind != ChoiceKind::Discard || !discards_tools(card) {
            return None;
        }
        let theirs = &s.state().players[1 - self.search.player as usize];
        Some(
            choice
                .options
                .iter()
                .filter(|o| {
                    matches!(o, Pick::Card(id) if theirs
                        .active
                        .iter()
                        .chain(&theirs.bench)
                        .any(|pk| pk.attached.contains(id)))
                })
                .take(choice.max as usize)
                .cloned()
                .collect(),
        )
    }

    /// X stopped in the Active Spot (Nothing stops it): switching it out ends a lockout or a
    /// Special Condition. Each switching card in the hand to each Benched Pokémon, the retreat
    /// to each when X keeps what its attack needs, and, for the retreat way with no switching
    /// card in the hand, the attachment of a Basic Energy card onto each Benched Pokémon to pay
    /// the retreat back (before a draw finds a switching card): each an option, valued. None
    /// when there is none: the getting rules look for a switching card.
    fn switch_outs(
        &self,
        s: &Session,
        needs: &[Need],
        kept: &[Id],
        way: &Wanted,
    ) -> Result<Option<Decision>, SolveError> {
        let state = s.state();
        let player = self.search.player;
        let legal = self.legal(s);
        let me = &state.players[player as usize];
        let Some(x) = me.active.as_ref().map(|pk| pk.stack[0]) else {
            return Ok(None);
        };
        let mut plays: Vec<(Command, Option<Id>)> = Vec::new();
        for pk in &me.bench {
            let to = pk.stack[0];
            let mut seen: Vec<&str> = Vec::new();
            for &id in &me.hand {
                let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                    continue;
                };
                let command = Command::PlayCard { card: id };
                if seen.contains(&print) || !switching(card) || !legal.contains(&command) {
                    continue;
                }
                seen.push(print);
                plays.push((command, Some(to)));
            }
            let retreat = Command::Retreat { to };
            if legal.contains(&retreat) {
                let keeps = self.simulate(s, &retreat).is_some_and(|after| {
                    self.in_play(&after)
                        .into_iter()
                        .find(|pk| pk.bottom == x)
                        .and_then(|pk| Self::cost_of(way, pk.top))
                        .is_some_and(|cost| self.short(&after, x, &cost, &[]) == 0)
                });
                if keeps {
                    plays.push((retreat, None));
                }
            }
        }
        if way.moved == Move::Retreat
            && plays
                .iter()
                .all(|(command, _)| matches!(command, Command::Retreat { .. }))
            && !energy_attached_this_turn(state, player)
            && !retreated_this_turn(state, player)
        {
            for pk in &me.bench {
                let mut seen: Vec<&str> = Vec::new();
                for &id in &me.hand {
                    let (Some(card), Some(print)) = (s.card(id), state.print_of(id)) else {
                        continue;
                    };
                    let command = Command::AttachEnergy {
                        card: id,
                        onto: pk.stack[0],
                    };
                    if seen.contains(&print)
                        || card.kind != Kind::Energy
                        || cards::attach_script(card).is_some()
                        || !legal.contains(&command)
                    {
                        continue;
                    }
                    seen.push(print);
                    plays.push((command, None));
                }
            }
        }
        if plays.is_empty() {
            return Ok(None);
        }
        let mut lines = Vec::new();
        for (command, to) in plays {
            self.switch_out_to.set(to);
            let step = Step::Command(command);
            let (play, print) = self.option_of(s, &step);
            let line = self.after(s, needs, kept, "", step);
            lines.push((play, print, line));
        }
        self.switch_out_to.set(None);
        let lines = self.not_refused(lines)?;
        Ok(Some(if lines.is_empty() {
            Decision::End
        } else {
            Decision::Line(one_or_options(s, lines))
        }))
    }

    /// The choices of an effect that attaches Energy, with several wanted Pokémon short of
    /// Energy (`docs/solver.md`, "Shared limits"): the Pokémon it attaches to, each wanted
    /// Pokémon short whose X the choice offers, and the Energy it attaches, for each such
    /// wanted Pokémon the first card that fills a unit of it (one per print). None with fewer
    /// than two: `board_answer` answers it.
    pub(super) fn accelerator_options(
        &self,
        s: &Session,
        choice: &crate::engine::Choice,
        playing: &str,
    ) -> Option<Vec<Vec<Pick>>> {
        let wanted = self.wanted();
        if wanted.len() < 2
            || choice.max < 1
            || !self
                .search
                .cards
                .named(playing)
                .iter()
                .any(|c| attaches(c).is_some())
        {
            return None;
        }
        let state = s.state();
        let mut out: Vec<Vec<Pick>> = Vec::new();
        let mut prints: Vec<Option<String>> = Vec::new();
        for way in wanted.iter().filter(|w| w.has_energy()) {
            let Some((x, cost)) = self.target_x(s, way) else {
                continue;
            };
            let short = self.short(s, x, &cost, &[]);
            if short == 0 || short == u32::MAX {
                continue;
            }
            let pick = match choice.kind {
                ChoiceKind::Benched | ChoiceKind::InPlay | ChoiceKind::Promote => {
                    Some(Pick::Card(x)).filter(|p| choice.options.contains(p))
                }
                ChoiceKind::Search => choice
                    .options
                    .iter()
                    .find(|o| {
                        let card = match o {
                            Pick::Card(id) => s.card(*id),
                            Pick::Print(print) => self.search.cards.of_print(print),
                            _ => None,
                        };
                        card.is_some_and(|card| self.short(s, x, &cost, &[card]) < short)
                    })
                    .cloned(),
                _ => None,
            };
            let Some(pick) = pick.filter(|p| choice.allows(std::slice::from_ref(p))) else {
                continue;
            };
            let print = match &pick {
                Pick::Card(id) if choice.kind == ChoiceKind::Search => {
                    state.print_of(*id).map(str::to_string)
                }
                Pick::Print(print) => Some(print.clone()),
                _ => None,
            };
            let seen = out.contains(&vec![pick.clone()]) || (print.is_some() && prints.contains(&print));
            if !seen {
                prints.push(print);
                out.push(vec![pick]);
            }
        }
        (out.len() > 1).then_some(out)
    }

    /// The board rules' answer to a choice of a play toward the way's pieces: X where a Benched
    /// Pokémon is asked (Switch; the Pokémon a switch out takes), the Basic Rare Candy evolves
    /// and the Stage 2 it takes, a switching mode, X and an Energy that fills a unit it is
    /// short of for an effect that attaches Energy, the opponent's Tools for a card that
    /// discards Tools, the first set that pays the Retreat Cost. None: the getting rules
    /// answer it.
    pub(super) fn board_answer(
        &self,
        s: &Session,
        choice: &crate::engine::Choice,
        playing: &str,
    ) -> Option<Vec<Pick>> {
        let first = || match choice.only.first() {
            Some(only) => only.clone(),
            None => choice.options.iter().take(choice.min as usize).cloned().collect(),
        };
        if choice.kind == ChoiceKind::RetreatCost {
            return Some(first());
        }
        // The wanted Pokémon the choice serves: the one switched into the Active Spot, the one
        // Rare Candy puts into play, the one an effect attaches Energy onto; the first else.
        let wanted = self.wanted();
        let first_way = wanted.first()?;
        let serves = |f: &dyn Fn(&Wanted) -> bool| wanted.iter().find(|w| f(w)).unwrap_or(first_way).clone();
        let way = match choice.kind {
            ChoiceKind::Benched | ChoiceKind::Promote => {
                serves(&|w| w.place == Place::Active && !spot_taken(w) && !self.x_active(s, w))
            }
            ChoiceKind::InPlay | ChoiceKind::Evolution => {
                serves(&|w| w.put == Put::Candy && self.x_placed(s, w).is_none())
            }
            _ => first_way.clone(),
        };
        // The one short of Energy whose X the choice can take, else the first asking for Energy.
        let energy_way = serves(&|w| {
            w.has_energy()
                && self.target_x(s, w).is_some_and(|(x, cost)| {
                    self.short(s, x, &cost, &[]) > 0
                        && (choice.kind == ChoiceKind::Search || choice.options.contains(&Pick::Card(x)))
                })
        });
        let energy_way = if energy_way.has_energy() {
            energy_way
        } else {
            serves(&Wanted::has_energy)
        };
        let state = s.state();
        let in_play = self.in_play(s);
        let played: Vec<&Card> = self.search.cards.named(playing);
        if let Some(card) = played.iter().find(|c| discards_tools(c))
            && let Some(picks) = self.off_choice(s, choice, card)
        {
            return Some(picks);
        }
        let accelerating = energy_way.has_energy() && played.iter().any(|c| attaches(c).is_some());
        if accelerating && let Some((x, cost)) = self.target_x(s, &energy_way) {
            let pick = match choice.kind {
                ChoiceKind::Benched | ChoiceKind::InPlay | ChoiceKind::Promote => {
                    Some(Pick::Card(x)).filter(|p| choice.options.contains(p))
                }
                ChoiceKind::Search => {
                    let short = self.short(s, x, &cost, &[]);
                    choice
                        .options
                        .iter()
                        .find(|o| {
                            let card = match o {
                                Pick::Card(id) => s.card(*id),
                                Pick::Print(print) => self.search.cards.of_print(print),
                                _ => None,
                            };
                            card.is_some_and(|card| self.short(s, x, &cost, &[card]) < short)
                        })
                        .cloned()
                }
                _ => None,
            };
            if let Some(pick) = pick
                && choice.max >= 1
                && choice.allows(std::slice::from_ref(&pick))
            {
                return Some(vec![pick]);
            }
        }
        let pick = match choice.kind {
            ChoiceKind::Benched | ChoiceKind::Promote => match self.switch_out_to.take() {
                Some(to) => Some(Pick::Card(to)).filter(|p| choice.options.contains(p)),
                None => in_play
                    .iter()
                    .filter(|pk| !pk.active && self.is_x(&way, pk.top_print, pk.top))
                    .min_by_key(|pk| match self.target_x(s, &way) {
                        Some((target, _)) if target == pk.bottom => 0,
                        _ => 1,
                    })
                    .map(|pk| Pick::Card(pk.bottom))
                    .filter(|p| choice.options.contains(p)),
            },
            ChoiceKind::InPlay => {
                let hand = &state.players[self.search.player as usize].hand;
                let stage_2s: Vec<&Card> = hand
                    .iter()
                    .filter_map(|&id| Some((state.print_of(id)?, s.card(id)?)))
                    .filter(|(print, card)| self.is_x(&way, print, card))
                    .map(|(_, card)| card)
                    .collect();
                let mut fitting: Vec<&InPlay> = in_play
                    .iter()
                    .filter(|pk| {
                        Self::place_allows(&way, pk.active)
                            && choice.options.contains(&Pick::Card(pk.bottom))
                            && stage_2s
                                .iter()
                                .any(|c| crate::engine::skips_stage_1(self.search.cards, c, &pk.top.name))
                    })
                    .collect();
                // The Active only when the way needs it there.
                fitting.sort_by_key(|pk| pk.active != (way.moved == Move::Stay));
                fitting.first().map(|pk| Pick::Card(pk.bottom))
            }
            ChoiceKind::Evolution => choice
                .options
                .iter()
                .find(|o| match o {
                    Pick::Card(id) => state
                        .print_of(*id)
                        .zip(s.card(*id))
                        .is_some_and(|(print, card)| self.is_x(&way, print, card)),
                    Pick::Print(print) => self
                        .search
                        .cards
                        .of_print(print)
                        .is_some_and(|card| self.is_x(&way, print, card)),
                    _ => false,
                })
                .cloned(),
            ChoiceKind::Mode => {
                let card = played.first()?;
                let script = cards::of(&card.id)?.effect.script()?;
                let modes = script.steps.iter().find_map(|e| match e {
                    Effect::Modes(modes) => Some(modes),
                    _ => None,
                })?;
                let i = modes
                    .iter()
                    .position(|mode| mode.iter().any(|e| e.walk().any(|f| f.switches_your_active)))?;
                Some(Pick::Count(i as u32)).filter(|p| choice.options.contains(p))
            }
            _ => return None,
        };
        Some(match pick {
            Some(pick) if choice.max >= 1 && choice.allows(std::slice::from_ref(&pick)) => vec![pick],
            _ => first(),
        })
    }
}

/// Whether the player's Active Pokémon was switched this turn (a switching card, a retreat).
fn active_switched_this_turn(state: &crate::game::State, player: crate::game::Player) -> bool {
    state
        .history
        .iter()
        .rev()
        .take_while(|step| step.turn == state.turn)
        .flat_map(|step| &step.action.changes)
        .any(|change| matches!(change.kind, ChangeKind::Switch { player: p, .. } if p == player))
}
