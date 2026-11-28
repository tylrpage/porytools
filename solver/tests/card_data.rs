//! Card data over the real `cards.json`: a print → the card's fields.

use porytools_solver::card_data::{Cards, Damage, Kind, RuleBox};

fn cards() -> Cards {
    let path = format!("{}/../web/public/data/cards.json", env!("CARGO_MANIFEST_DIR"));
    Cards::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn sprigatito_ex_reads_as_printed() {
    let cards = cards();
    let card = cards.of_print("PR-SV-87").unwrap();
    assert_eq!(card.name, "Sprigatito ex");
    assert_eq!(card.kind, Kind::Pokemon);
    assert!(card.is_basic_pokemon());
    assert_eq!(card.hp, Some(200));
    assert_eq!(card.types, ["Grass"]);
    assert_eq!(card.weakness.as_deref(), Some("Fire"));
    assert_eq!(card.retreat, Some(1));
    assert_eq!(card.rule_box(), Some(RuleBox::Ex));
    let scratch = &card.attacks[0];
    assert_eq!(scratch.name, "Scratch");
    assert_eq!(scratch.cost, ["Colorless"]);
    assert_eq!(scratch.damage, Some(Damage::Flat(20)));
}

#[test]
fn a_basic_energy_provides_its_type() {
    let cards = cards();
    let card = cards.of_print("SVE-1").unwrap();
    assert_eq!(card.name, "Basic Grass Energy");
    assert_eq!(card.kind, Kind::Energy);
    assert!(card.basic);
    assert_eq!(card.provides.as_deref(), Some("Grass"));
}

#[test]
fn damage_keeps_its_printed_form() {
    let cards = cards();
    let attack = |print: &str, name: &str| {
        let card = cards.of_print(print).unwrap();
        card.attacks.iter().find(|a| a.name == name).unwrap().damage
    };
    // Teal Mask Ogerpon ex: Myriad Leaf Shower "30+".
    assert_eq!(attack("TWM-25", "Myriad Leaf Shower"), Some(Damage::Plus(30)));
    // Koraidon: Primordial Beatdown "30×"; Tangrowth: Loom Over "150-".
    assert_eq!(attack("TEF-119", "Primordial Beatdown"), Some(Damage::Times(30)));
    assert_eq!(attack("TWM-2", "Loom Over"), Some(Damage::Minus(150)));
    // Leafeon: Leaflet Blessings does no damage.
    assert_eq!(attack("PRE-5", "Leaflet Blessings"), None);
}

#[test]
fn mega_ex_has_its_own_rule_box() {
    let cards = cards();
    let mega = cards.of_print("MEG-3").unwrap();
    assert_eq!(mega.name, "Mega Venusaur ex");
    assert_eq!(mega.rule_box(), Some(RuleBox::MegaEx));
    // A Pokémon without a Rule Box.
    assert_eq!(cards.of_print("PRE-5").unwrap().rule_box(), None);
}
