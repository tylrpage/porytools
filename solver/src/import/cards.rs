//! The card data the importer needs, read from the site's `cards.json` (`web/public/data/`).
//! The site passes only the cards whose names occur in the log or the decklist; tests read
//! the whole file.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::game::Print;

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub kind: Kind,
    pub name: String,
    /// The display print, used for the opponent's cards (no known print).
    pub id: Print,
    #[serde(default)]
    pub prints: Vec<Print>,
    #[serde(default)]
    pub trainer: Option<String>,
    #[serde(default)]
    pub stage: Option<String>,
    #[serde(default)]
    pub evolves_from: Option<String>,
    #[serde(default)]
    pub hp: Option<u32>,
    #[serde(default)]
    pub attacks: Vec<Attack>,
    #[serde(default)]
    pub abilities: Vec<Ability>,
    #[serde(default)]
    pub weakness: Option<String>,
    #[serde(default)]
    pub rules: Vec<String>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Pokemon,
    Trainer,
    Energy,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Attack {
    pub name: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Ability {
    pub name: String,
    #[serde(default)]
    pub text: String,
}

impl Card {
    pub fn is_tool(&self) -> bool {
        self.trainer.as_deref() == Some("Pokémon Tool")
    }

    pub fn is_stadium(&self) -> bool {
        self.trainer.as_deref() == Some("Stadium")
    }

    pub fn is_basic_pokemon(&self) -> bool {
        self.kind == Kind::Pokemon && self.stage.as_deref() == Some("Basic")
    }

    pub fn attack_index(&self, name: &str) -> Option<u8> {
        self.attacks.iter().position(|a| a.name == name).map(|i| i as u8)
    }

    pub fn has_ability(&self, name: &str) -> bool {
        self.abilities.iter().any(|a| a.name == name)
    }

    /// The text of the card's effect: a Trainer's rules, or the named Ability or attack.
    pub fn effect_text(&self, part: Option<&str>) -> String {
        match part {
            Some(name) => self
                .abilities
                .iter()
                .map(|a| (&a.name, &a.text))
                .chain(self.attacks.iter().map(|a| (&a.name, &a.text)))
                .find(|(n, _)| *n == name)
                .map(|(_, t)| t.clone())
                .unwrap_or_default(),
            None => self.rules.join(" "),
        }
    }
}

/// The cards by name and by print.
#[derive(Default, Debug)]
pub struct Cards {
    cards: Vec<Card>,
    by_name: BTreeMap<String, Vec<usize>>,
    by_print: BTreeMap<Print, usize>,
}

#[derive(Deserialize)]
struct CardsFile {
    cards: Vec<Card>,
}

impl Cards {
    /// Reads either the whole `cards.json` (`{ "cards": [...] }`) or a bare array of cards.
    pub fn from_json(json: &str) -> Result<Cards, String> {
        let cards = match serde_json::from_str::<CardsFile>(json) {
            Ok(file) => file.cards,
            Err(_) => serde_json::from_str::<Vec<Card>>(json).map_err(|e| format!("card data: {e}"))?,
        };
        Ok(Cards::new(cards))
    }

    pub fn new(cards: Vec<Card>) -> Cards {
        let mut db = Cards::default();
        for (i, card) in cards.iter().enumerate() {
            db.by_name.entry(card.name.clone()).or_default().push(i);
            db.by_print.insert(card.id.clone(), i);
            for p in &card.prints {
                db.by_print.insert(p.clone(), i);
            }
        }
        db.cards = cards;
        db
    }

    /// Every card (distinct game text) with this name.
    pub fn named(&self, name: &str) -> Vec<&Card> {
        self.by_name
            .get(name)
            .map(|v| v.iter().map(|&i| &self.cards[i]).collect())
            .unwrap_or_default()
    }

    pub fn of_print(&self, print: &str) -> Option<&Card> {
        self.by_print.get(print).map(|&i| &self.cards[i])
    }

    pub fn has_name(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }
}
