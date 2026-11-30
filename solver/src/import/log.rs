//! Reading a PTCG Live log: lines → entries (a main line, its "- " sub-entries, and their
//! "•" lists). Only the sentences are read here; what they mean for the table is `build.rs`.

use crate::game::Player;
use crate::game::action::EndReason;

/// Who a sentence is about: the importing player (`You`, player 0) or the opponent.
pub const YOU: Player = 0;
pub const OPPONENT: Player = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Active,
    Bench,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    CoinCall {
        who: Player,
        heads: bool,
    },
    CoinWon {
        who: Player,
    },
    GoFirst {
        who: Player,
        first: bool,
    },
    OpeningHand {
        who: Player,
    },
    Mulligan {
        who: Player,
    },
    /// "drew 1 more card because … took at least 1 mulligan."
    MulliganBonus {
        who: Player,
        count: u32,
    },
    TurnStart {
        who: Player,
    },
    Checkup,
    /// "drew Grookey." / "drew a card." (the draw for turn).
    Drew {
        who: Player,
        card: Option<String>,
    },
    PlayTo {
        who: Player,
        card: String,
        to: PlayDest,
    },
    Play {
        who: Player,
        card: String,
    },
    Attach {
        who: Player,
        card: String,
        onto: String,
        spot: Spot,
    },
    Evolve {
        who: Player,
        from: String,
        to: String,
        spot: Spot,
    },
    Retreat {
        who: Player,
        card: String,
    },
    NowActive {
        who: Player,
        card: String,
    },
    Used(Used),
    EndTurn {
        who: Player,
    },
    KnockedOut {
        who: Player,
        card: String,
    },
    /// "N's Zorua was discarded from Opponent's N's Zoroark ex."
    DiscardedFrom {
        card: String,
        who: Player,
        pokemon: String,
    },
    TookPrizes {
        who: Player,
        count: u32,
    },
    /// "Thwackey was added to Player's hand." (`None`: "A card was added …").
    AddedToHand {
        who: Player,
        card: Option<String>,
    },
    Counters {
        count: u32,
        who: Player,
        pokemon: String,
    },
    Activated {
        card: String,
    },
    Conceded {
        who: Player,
    },
    /// "All Prize cards taken. Player wins." / "Opponent took all of their Prize cards.
    /// Opponent wins." ("Opponent" there is Live's word, not a username), or "Knocked Out
    /// with no Benched Pokémon. Opponent wins."
    Won {
        who: Player,
        reason: EndReason,
    },
    /// "Player didn't take an action in time.": the turn ends.
    TimedOut {
        who: Player,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayDest {
    Active,
    Bench,
    Stadium,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    pub who: Player,
    pub pokemon: String,
    /// An attack or Ability name.
    pub what: String,
    /// The target and the damage, for an attack that names one.
    pub target: Option<(Player, String, u32)>,
    /// "took 100 more damage because of Grass Weakness."
    pub weakness: Option<String>,
    /// "took 30 less damage because of Fighting Resistance." (wording assumed, not yet seen
    /// in a real log).
    pub resistance: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SubEvent {
    /// "- 7 drawn cards." (the list follows).
    Drawn,
    /// "- Cards revealed from Mulligan 1" (the mulligan's number).
    MulliganReveal(u32),
    /// "- Player drew Psyduck." / "- Player drew 8 cards." (`card` or the list).
    Drew {
        who: Player,
        card: Option<String>,
        count: u32,
    },
    /// "drew 2 cards and played them to the Bench." (the list follows), or "drew Abra and
    /// played it to the Bench." (`card`).
    DrewToBench {
        who: Player,
        card: Option<String>,
        count: u32,
    },
    /// From the hand, or (`from`: "- Lillie's Pearl was discarded from Player's Genesect.")
    /// attached to that Pokémon of `who`'s.
    Discarded {
        who: Player,
        card: Option<String>,
        count: u32,
        from: Option<String>,
    },
    /// "- Player attached Basic Psychic Energy to Abra on the Bench." (an effect's attach).
    Attached {
        who: Player,
        card: String,
        onto: String,
        spot: Spot,
    },
    /// "- Player evolved Abra to Alakazam on the Bench." (Rare Candy).
    Evolved {
        who: Player,
        from: String,
        to: String,
        spot: Spot,
    },
    /// "- Player devolved Player's Alakazam to Abra in the Active Spot."
    Devolved {
        owner: Player,
        from: String,
        to: String,
    },
    /// "- Player put 22 damage counters on Player's Mega Rayquaza ex." Live names the
    /// effect's player as the owner even when the Pokémon is the other player's.
    PutCounters {
        who: Player,
        count: u32,
        owner: Player,
        pokemon: String,
    },
    /// "- Opponent moved 3 damage counters from Opponent's Dragapult ex to Opponent's
    /// Alakazam." (the same naming).
    MovedCounters {
        who: Player,
        count: u32,
        from: String,
        to: String,
    },
    /// "- Player's Kadabra took 100 damage." (an attack's damage to a Pokémon it names).
    TookDamage {
        owner: Player,
        pokemon: String,
        amount: u32,
    },
    /// "- Player flipped a coin and it landed on heads." / "flipped 2 coins, and 1 landed on
    /// heads."
    Coins {
        flips: u32,
        heads: u32,
    },
    /// "- Opponent shuffled their hand." (Special Red Card; the cards go to the bottom next).
    ShuffledHand {
        who: Player,
    },
    /// "- Opponent put 7 cards on the bottom of their deck." (the list may follow).
    ToBottom {
        who: Player,
        count: u32,
    },
    /// A line that changes nothing on the table: "Damage to Abra was prevented.", "Effects of
    /// Powerful Hand did not affect …", Ruler's Roar's "shuffled their cards." (a Live text
    /// quirk: it names the other player).
    Nothing,
    Shuffled {
        who: Player,
    },
    ShuffledInto {
        who: Player,
        card: Option<String>,
        count: u32,
    },
    /// "- Player moved Player's Basic Fire Energy to their hand." (`card`), or "moved
    /// Player's 2 cards to their hand." (`count`, the list follows).
    MovedToHand {
        who: Player,
        owner: Player,
        card: Option<String>,
        count: u32,
    },
    SwitchedWith {
        owner: Player,
        from: String,
        to: String,
    },
    Condition {
        owner: Player,
        pokemon: String,
        condition: String,
    },
    Recovered {
        owner: Player,
        pokemon: String,
    },
    /// "- Player's Mega Lucario ex healed 110 damage."
    Healed {
        owner: Player,
        pokemon: String,
        amount: u32,
    },
    DamageBreakdown,
    CardsDiscardedFrom {
        count: u32,
        owner: Player,
        pokemon: String,
    },
    Used(Used),
    Chose {
        who: Player,
        what: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sub {
    pub line: usize,
    pub event: SubEvent,
    /// The "•" lines under it, as written.
    pub bullets: Vec<String>,
}

impl Sub {
    /// The bullets as card names ("Psyduck, Tool Scrapper" → two names).
    pub fn names(&self) -> Vec<String> {
        self.bullets
            .iter()
            .flat_map(|b| b.split(", "))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// 1-based line number in the log.
    pub line: usize,
    pub text: String,
    pub event: Event,
    pub subs: Vec<Sub>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unreadable {
    pub line: usize,
    pub text: String,
    pub message: String,
}

/// A read log: the entries up to the first line that couldn't be read, and that line.
#[derive(Clone, Debug)]
pub struct Log {
    /// The usernames, You first. Only used to read the log; never stored.
    pub names: [String; 2],
    pub entries: Vec<Entry>,
    pub unreadable: Option<Unreadable>,
}

/// Whether the text looks like a PTCG Live log ("Setup", then an opening-hand line).
pub fn looks_like_live_log(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    lines.next() == Some("Setup") && text.contains(" cards for the opening hand.")
}

pub fn read(text: &str) -> Result<Log, Unreadable> {
    let text = text.replace('\u{2019}', "'").replace('\r', "");
    let lines: Vec<&str> = text.lines().collect();
    let names = find_names(&lines)?;
    let r = Reader { names: &names };
    let mut entries: Vec<Entry> = Vec::new();
    let mut unreadable = None;
    for (i, raw) in lines.iter().enumerate() {
        let line = i + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || (trimmed == "Setup" && entries.is_empty()) {
            continue;
        }
        let fail = |message: &str| Unreadable {
            line,
            text: trimmed.to_string(),
            message: message.to_string(),
        };
        if let Some(bullet) = trimmed.strip_prefix('•') {
            match entries.last_mut().and_then(|e| e.subs.last_mut()) {
                Some(sub) => sub.bullets.push(bullet.trim().to_string()),
                None => {
                    unreadable = Some(fail("a list with no line above it"));
                    break;
                }
            }
        } else if let Some(sub) = trimmed.strip_prefix("- ") {
            let Some(entry) = entries.last_mut() else {
                unreadable = Some(fail("a sub-entry with no line above it"));
                break;
            };
            match r.sub(sub) {
                Some(event) => entry.subs.push(Sub {
                    line,
                    event,
                    bullets: Vec::new(),
                }),
                None => {
                    unreadable = Some(fail("the importer can't read this line yet"));
                    break;
                }
            }
        } else {
            match r.main(trimmed) {
                Some(event) => entries.push(Entry {
                    line,
                    text: trimmed.to_string(),
                    event,
                    subs: Vec::new(),
                }),
                None => {
                    unreadable = Some(fail("the importer can't read this line yet"));
                    break;
                }
            }
        }
    }
    Ok(Log {
        names,
        entries,
        unreadable,
    })
}

/// The two usernames, from the opening-hand lines; You are the one whose hand is listed.
fn find_names(lines: &[&str]) -> Result<[String; 2], Unreadable> {
    let mut found: Vec<(String, bool)> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if let Some(name) = l.trim().strip_suffix(" drew 7 cards for the opening hand.") {
            let listed = lines[i + 1..]
                .iter()
                .map(|l| l.trim())
                .take_while(|l| l.starts_with("- ") || l.starts_with('•'))
                .any(|l| l.starts_with('•'));
            match found.iter_mut().find(|(n, _)| n == name) {
                Some(f) => f.1 |= listed,
                None => found.push((name.to_string(), listed)),
            }
        }
    }
    let fail = |message: &str| Unreadable {
        line: 1,
        text: String::new(),
        message: message.to_string(),
    };
    if found.len() != 2 {
        return Err(fail(
            "this doesn't look like a PTCG Live log: no opening hands for two players",
        ));
    }
    match (found[0].1, found[1].1) {
        (true, false) => Ok([found[0].0.clone(), found[1].0.clone()]),
        (false, true) => Ok([found[1].0.clone(), found[0].0.clone()]),
        _ => Err(fail(
            "can't tell which player is you: the log should list your opening hand",
        )),
    }
}

struct Reader<'a> {
    names: &'a [String; 2],
}

fn number(s: &str) -> Option<u32> {
    s.parse().ok()
}

/// "2 cards" → 2, "a card" / "1 card" → 1.
fn count_of(s: &str, noun: &str) -> Option<u32> {
    if s == format!("a {noun}") {
        return Some(1);
    }
    let (n, rest) = s.split_once(' ')?;
    (rest == noun || rest == format!("{noun}s")).then_some(())?;
    number(n)
}

impl Reader<'_> {
    /// The player a text starts with ("Player " or "Player's "), longest name first, and
    /// the rest of the text.
    fn who<'t>(&self, text: &'t str, possessive: bool) -> Option<(Player, &'t str)> {
        let mut order = [0usize, 1];
        order.sort_by_key(|&i| std::cmp::Reverse(self.names[i].len()));
        order.into_iter().find_map(|i| {
            let rest = text.strip_prefix(self.names[i].as_str())?;
            let rest = if possessive {
                rest.strip_prefix("'s ")?
            } else {
                rest.strip_prefix(' ')?
            };
            Some((i as Player, rest))
        })
    }

    /// "Opponent's N's Zorua" → (1, "N's Zorua").
    fn owned(&self, text: &str) -> Option<(Player, String)> {
        let (p, rest) = self.who(text, true)?;
        Some((p, rest.to_string()))
    }

    fn spot(rest: &str) -> Option<(&str, Spot)> {
        if let Some(x) = rest.strip_suffix(" in the Active Spot.") {
            Some((x, Spot::Active))
        } else {
            rest.strip_suffix(" on the Bench.").map(|x| (x, Spot::Bench))
        }
    }

    fn main(&self, t: &str) -> Option<Event> {
        if t == "Pokémon Checkup" {
            return Some(Event::Checkup);
        }
        if let Some(name) = t.strip_suffix("'s Turn") {
            let spaced = format!("{name} ");
            let (who, rest) = self.who(&spaced, false)?;
            return rest.is_empty().then_some(Event::TurnStart { who });
        }
        if let Some(before) = t.strip_suffix(" wins.")
            && let Some((how, winner)) = before.rsplit_once(". ")
        {
            let spaced = format!("{winner} ");
            let (who, rest) = self.who(&spaced, false)?;
            rest.is_empty().then_some(())?;
            // "Player conceded." / Live's own "You conceded." and "Opponent conceded."
            if how.ends_with(" conceded") {
                return Some(Event::Conceded { who: 1 - who });
            }
            if how.contains("Prize cards") {
                return Some(Event::Won {
                    who,
                    reason: EndReason::Prizes,
                });
            }
            if how == "Knocked Out with no Benched Pokémon" {
                return Some(Event::Won {
                    who,
                    reason: EndReason::NoPokemon,
                });
            }
            return None;
        }
        if let Some((who, rest)) = self.who(t, false) {
            return self.player_sentence(who, rest);
        }
        if let Some((who, rest)) = self.who(t, true) {
            return self.pokemon_sentence(who, rest);
        }
        self.other_sentence(t)
    }

    fn player_sentence(&self, who: Player, rest: &str) -> Option<Event> {
        let ev = match rest {
            "chose heads for the opening coin flip." => Event::CoinCall { who, heads: true },
            "chose tails for the opening coin flip." => Event::CoinCall { who, heads: false },
            "won the coin toss." => Event::CoinWon { who },
            "decided to go first." => Event::GoFirst { who, first: true },
            "decided to go second." => Event::GoFirst { who, first: false },
            "drew 7 cards for the opening hand." => Event::OpeningHand { who },
            "took a mulligan." => Event::Mulligan { who },
            "didn't take an action in time." => Event::TimedOut { who },
            "ended their turn." => Event::EndTurn { who },
            "drew a card." => Event::Drew { who, card: None },
            _ => {
                if let Some(r) = rest.strip_prefix("drew ")
                    && let Some((n, _)) = r.split_once(" more card")
                    && r.contains(" took at least ")
                {
                    return Some(Event::MulliganBonus {
                        who,
                        count: number(n)?,
                    });
                }
                if let Some(r) = rest.strip_prefix("played ") {
                    if let Some(card) = r.strip_suffix(" to the Active Spot.") {
                        return Some(Event::PlayTo {
                            who,
                            card: card.into(),
                            to: PlayDest::Active,
                        });
                    }
                    if let Some(card) = r.strip_suffix(" to the Bench.") {
                        return Some(Event::PlayTo {
                            who,
                            card: card.into(),
                            to: PlayDest::Bench,
                        });
                    }
                    if let Some(card) = r.strip_suffix(" to the Stadium spot.") {
                        return Some(Event::PlayTo {
                            who,
                            card: card.into(),
                            to: PlayDest::Stadium,
                        });
                    }
                    return Some(Event::Play {
                        who,
                        card: r.strip_suffix('.')?.into(),
                    });
                }
                if let Some(r) = rest.strip_prefix("attached ") {
                    let (x, spot) = Self::spot(r)?;
                    let (card, onto) = x.split_once(" to ")?;
                    return Some(Event::Attach {
                        who,
                        card: card.into(),
                        onto: onto.into(),
                        spot,
                    });
                }
                if let Some(r) = rest.strip_prefix("evolved ") {
                    let (x, spot) = Self::spot(r)?;
                    let (from, to) = x.split_once(" to ")?;
                    return Some(Event::Evolve {
                        who,
                        from: from.into(),
                        to: to.into(),
                        spot,
                    });
                }
                if let Some(r) = rest.strip_prefix("retreated ") {
                    return Some(Event::Retreat {
                        who,
                        card: r.strip_suffix(" to the Bench.")?.into(),
                    });
                }
                if let Some(r) = rest.strip_prefix("took ")
                    && let Some(n) = r.strip_suffix(" mulligans.")
                {
                    number(n)?;
                    return Some(Event::Mulligan { who });
                }
                if let Some(r) = rest.strip_prefix("took ") {
                    let r = r.strip_suffix('.')?;
                    return Some(Event::TookPrizes {
                        who,
                        count: count_of(r, "Prize card")?,
                    });
                }
                if let Some(r) = rest.strip_prefix("drew ") {
                    return Some(Event::Drew {
                        who,
                        card: Some(r.strip_suffix('.')?.into()),
                    });
                }
                return None;
            }
        };
        Some(ev)
    }

    fn pokemon_sentence(&self, who: Player, rest: &str) -> Option<Event> {
        if let Some(card) = rest.strip_suffix(" was Knocked Out!") {
            return Some(Event::KnockedOut {
                who,
                card: card.into(),
            });
        }
        if let Some(card) = rest.strip_suffix(" is now in the Active Spot.") {
            return Some(Event::NowActive {
                who,
                card: card.into(),
            });
        }
        self.used(who, rest).map(Event::Used)
    }

    /// "Dipplin used Do the Wave on Opponent's Budew for 80 damage. …" (after "Player's ").
    fn used(&self, who: Player, rest: &str) -> Option<Used> {
        let (pokemon, after) = rest.split_once(" used ")?;
        let mut used = Used {
            who,
            pokemon: pokemon.into(),
            what: String::new(),
            target: None,
            weakness: None,
            resistance: None,
        };
        // Find " on <name>'s " to split the attack from its target.
        let target_at = self
            .names
            .iter()
            .filter_map(|n| after.find(&format!(" on {n}'s ")))
            .min();
        match target_at {
            None => used.what = after.strip_suffix('.')?.into(),
            Some(at) => {
                used.what = after[..at].into();
                let (target_owner, t) = self.who(&after[at + 4..], true)?;
                let (target, more) = t.split_once(" for ")?;
                let (dmg, more) = more.split_once(" damage.")?;
                used.target = Some((target_owner, target.into(), number(dmg)?));
                let more = more.trim();
                if !more.is_empty() {
                    let (_, w) = self.who(more, true)?;
                    if let Some((_, w)) = w.split_once(" more damage because of ") {
                        used.weakness = Some(w.strip_suffix(" Weakness.")?.into());
                    } else {
                        let (_, r) = w.split_once(" less damage because of ")?;
                        used.resistance = Some(r.strip_suffix(" Resistance.")?.into());
                    }
                }
            }
        }
        Some(used)
    }

    fn other_sentence(&self, t: &str) -> Option<Event> {
        if let Some(r) = t.strip_suffix(" hand.") {
            let (card, owner) = r.split_once(" was added to ")?;
            let spaced = format!("{owner} ");
            let (who, rest) = self.who(&spaced, true)?;
            rest.is_empty().then_some(())?;
            let card = (card != "A card").then(|| card.to_string());
            return Some(Event::AddedToHand { who, card });
        }
        if let Some((card, from)) = t.split_once(" was discarded from ") {
            let (who, pokemon) = self.owned(from.strip_suffix('.')?)?;
            return Some(Event::DiscardedFrom {
                card: card.into(),
                who,
                pokemon,
            });
        }
        if let Some(card) = t.strip_suffix(" was activated.") {
            return Some(Event::Activated { card: card.into() });
        }
        if let Some((n, rest)) = t.split_once(" damage counter") {
            let rest = rest.trim_start_matches('s');
            let rest = rest
                .strip_prefix(" was placed on ")
                .or_else(|| rest.strip_prefix(" were placed on "))?;
            let (target, _reason) = rest.split_once(" for ")?;
            let (who, pokemon) = self.owned(target)?;
            return Some(Event::Counters {
                count: number(n)?,
                who,
                pokemon,
            });
        }
        None
    }

    fn sub(&self, t: &str) -> Option<SubEvent> {
        if t == "Damage breakdown:" {
            return Some(SubEvent::DamageBreakdown);
        }
        if let Some(n) = t.strip_prefix("Cards revealed from Mulligan ") {
            return Some(SubEvent::MulliganReveal(number(n)?));
        }
        if (t.starts_with("Damage to ") && t.ends_with(" was prevented."))
            || (t.starts_with("Effects of ") && t.contains(" did not affect "))
        {
            return Some(SubEvent::Nothing);
        }
        if let Some(r) = t.strip_suffix(" drawn cards.") {
            number(r)?;
            return Some(SubEvent::Drawn);
        }
        if let Some((n, rest)) = t
            .split_once(" were discarded from ")
            .or_else(|| t.split_once(" was discarded from "))
        {
            let (owner, pokemon) = self.owned(rest.strip_suffix('.')?)?;
            return Some(match count_of(n, "card") {
                Some(count) => SubEvent::CardsDiscardedFrom {
                    count,
                    owner,
                    pokemon,
                },
                // "- Basic Fighting Energy was discarded from Opponent's Moltres." (a
                // Retreat Cost).
                None => SubEvent::Discarded {
                    who: owner,
                    card: Some(n.into()),
                    count: 1,
                    from: Some(pokemon),
                },
            });
        }
        if let Some((who, rest)) = self.who(t, false) {
            return self.player_sub(who, rest);
        }
        if let Some((owner, rest)) = self.who(t, true) {
            if let Some((from, to)) = rest.split_once(" was switched with ") {
                let to = to.strip_suffix(" to become the Active Pokémon.")?;
                let (_, to) = self.owned(to)?;
                return Some(SubEvent::SwitchedWith {
                    owner,
                    from: from.into(),
                    to,
                });
            }
            if let Some(pokemon) = rest.strip_suffix(" has recovered from all Special Conditions.") {
                return Some(SubEvent::Recovered {
                    owner,
                    pokemon: pokemon.into(),
                });
            }
            if let Some((pokemon, amount)) = rest.split_once(" healed ") {
                return Some(SubEvent::Healed {
                    owner,
                    pokemon: pokemon.into(),
                    amount: number(amount.strip_suffix(" damage.")?)?,
                });
            }
            if let Some((pokemon, amount)) = rest.split_once(" took ")
                && let Some(amount) = amount.strip_suffix(" damage.")
            {
                return Some(SubEvent::TookDamage {
                    owner,
                    pokemon: pokemon.into(),
                    amount: number(amount)?,
                });
            }
            if let Some((pokemon, cond)) = rest.split_once(" is now ") {
                return Some(SubEvent::Condition {
                    owner,
                    pokemon: pokemon.into(),
                    condition: cond.strip_suffix('.')?.into(),
                });
            }
            return self.used(owner, rest).map(SubEvent::Used);
        }
        None
    }

    fn player_sub(&self, who: Player, rest: &str) -> Option<SubEvent> {
        if rest == "shuffled their deck." {
            return Some(SubEvent::Shuffled { who });
        }
        if rest == "shuffled their hand." {
            return Some(SubEvent::ShuffledHand { who });
        }
        if rest == "shuffled their cards." {
            return Some(SubEvent::Nothing);
        }
        if let Some(r) = rest.strip_prefix("flipped ") {
            if let Some(h) = r.strip_prefix("a coin and it landed on ") {
                let heads = match h {
                    "heads." => 1,
                    "tails." => 0,
                    _ => return None,
                };
                return Some(SubEvent::Coins { flips: 1, heads });
            }
            let (n, h) = r.split_once(" coins, and ")?;
            let (h, _) = h.split_once(" landed on heads.")?;
            return Some(SubEvent::Coins {
                flips: number(n)?,
                heads: number(h)?,
            });
        }
        if let Some(r) = rest.strip_prefix("put ")
            && let Some(r) = r.strip_suffix(" on the bottom of their deck.")
        {
            return Some(SubEvent::ToBottom {
                who,
                count: count_of(r, "card")?,
            });
        }
        if let Some(r) = rest.strip_prefix("put ")
            && let Some((n, target)) = r.split_once(" damage counter")
        {
            let n = if n == "a" { 1 } else { number(n)? };
            let target = target.trim_start_matches('s').strip_prefix(" on ")?;
            let (owner, pokemon) = self.owned(target.strip_suffix('.')?)?;
            return Some(SubEvent::PutCounters {
                who,
                count: n,
                owner,
                pokemon,
            });
        }
        if let Some(r) = rest.strip_prefix("moved ")
            && let Some((n, r)) = r.split_once(" damage counter")
        {
            let n = if n == "a" { 1 } else { number(n)? };
            let r = r.trim_start_matches('s').strip_prefix(" from ")?;
            let (from, to) = r.strip_suffix('.')?.split_once(" to ")?;
            return Some(SubEvent::MovedCounters {
                who,
                count: n,
                from: self.owned(from)?.1,
                to: self.owned(to)?.1,
            });
        }
        if let Some(r) = rest.strip_prefix("attached ") {
            let (x, spot) = Self::spot(r)?;
            let (card, onto) = x.split_once(" to ")?;
            return Some(SubEvent::Attached {
                who,
                card: card.into(),
                onto: onto.into(),
                spot,
            });
        }
        if let Some(r) = rest.strip_prefix("evolved ") {
            let (x, spot) = Self::spot(r)?;
            let (from, to) = x.split_once(" to ")?;
            return Some(SubEvent::Evolved {
                who,
                from: from.into(),
                to: to.into(),
                spot,
            });
        }
        if let Some(r) = rest.strip_prefix("devolved ") {
            let (x, _) = Self::spot(r)?;
            let (from, to) = x.split_once(" to ")?;
            let (owner, from) = self.owned(from)?;
            return Some(SubEvent::Devolved {
                owner,
                from,
                to: to.into(),
            });
        }
        if let Some(what) = rest.strip_prefix("chose ") {
            return Some(SubEvent::Chose {
                who,
                what: what.into(),
            });
        }
        if let Some(r) = rest.strip_prefix("drew ") {
            if let Some(n) = r.strip_suffix(" and played them to the Bench.") {
                return Some(SubEvent::DrewToBench {
                    who,
                    card: None,
                    count: count_of(n, "card")?,
                });
            }
            if let Some(card) = r.strip_suffix(" and played it to the Bench.") {
                return Some(SubEvent::DrewToBench {
                    who,
                    card: Some(card.into()),
                    count: 1,
                });
            }
            let r = r.strip_suffix('.')?;
            return Some(match count_of(r, "card") {
                Some(count) => SubEvent::Drew {
                    who,
                    card: None,
                    count,
                },
                None => SubEvent::Drew {
                    who,
                    card: Some(r.into()),
                    count: 1,
                },
            });
        }
        if let Some(r) = rest.strip_prefix("discarded ") {
            let r = r.strip_suffix('.')?;
            return Some(match count_of(r, "card") {
                Some(count) => SubEvent::Discarded {
                    who,
                    card: None,
                    count,
                    from: None,
                },
                None => SubEvent::Discarded {
                    who,
                    card: Some(r.into()),
                    count: 1,
                    from: None,
                },
            });
        }
        if let Some(r) = rest.strip_prefix("shuffled ") {
            let r = r.strip_suffix(" into their deck.")?;
            return Some(match count_of(r, "card") {
                Some(count) => SubEvent::ShuffledInto {
                    who,
                    card: None,
                    count,
                },
                None => SubEvent::ShuffledInto {
                    who,
                    card: Some(r.into()),
                    count: 1,
                },
            });
        }
        if let Some(r) = rest.strip_prefix("moved ") {
            let r = r.strip_suffix(" to their hand.")?;
            let (owner, card) = self.owned(r)?;
            return Some(match count_of(&card, "card") {
                Some(count) => SubEvent::MovedToHand {
                    who,
                    owner,
                    card: None,
                    count,
                },
                None => SubEvent::MovedToHand {
                    who,
                    owner,
                    card: Some(card),
                    count: 1,
                },
            });
        }
        None
    }
}
