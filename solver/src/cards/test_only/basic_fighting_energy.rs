// Basic Fighting Test Energy (TEST-21), test-only: "As long as this card is attached to a
// Pokémon, it provides {C} Energy. If this card is attached to a Basic Pokémon, it provides
// {F} Energy instead." Tests a `provides` with a condition on the Pokémon it's attached to
// (as Prism Energy ASC-216 will need).

card! {
    name: "Basic Fighting Test Energy",
    print: "TEST-21",
    review: Draft,
    energy: vec![provides(Colorless), provides(Fighting).when(basic_pokemon())],
}

#[cfg(test)]
mod tests {
    use crate::cards::testing::*;
    use crate::cards::{Unit, energy_provided};
    use crate::engine::Type;

    #[test]
    fn it_provides_fighting_on_a_basic_and_colorless_otherwise() {
        let card = cards().of_print(BASIC_FIGHTING_ENERGY).unwrap();
        let riolu = cards().of_print("SCR-81").unwrap(); // Basic
        let hariyama = cards().of_print("MEG-73").unwrap(); // Stage 1
        assert_eq!(energy_provided(card, riolu), vec![Unit(vec![Type::Fighting])]);
        assert_eq!(energy_provided(card, hariyama), vec![Unit(vec![Type::Colorless])]);
    }

    #[test]
    fn on_riolu_it_pays_punchs_fighting_symbol() {
        // Riolu (Basic) Punch {F}{C}: this card pays {F}, Mist Energy {C}.
        let mut s = with_attached("SCR-81", &[], &[BASIC_FIGHTING_ENERGY, "TEF-161"]);
        attack(&mut s, 0);
        assert_checks(&s);
    }
}
