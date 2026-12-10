// Every Type Test Energy (TEST-34), test-only: "As long as this card is attached to a Pokémon,
// it provides every type of Energy but provides only 1 Energy at a time." One unit that counts
// as every type, as Prism Energy (ASC-216) gives a Basic Pokémon; it tests that one unit
// counts for several Energy attached parts of a goal (`docs/solver.md`, "Same copy").

use crate::cards::{Provides, Unit};

card! {
    name: "Every Type Test Energy",
    print: "TEST-34",
    review: Draft,
    energy: Provides {
        units: vec![Unit(vec![
            Type::Grass,
            Type::Fire,
            Type::Water,
            Type::Lightning,
            Type::Psychic,
            Type::Fighting,
            Type::Darkness,
            Type::Metal,
            Type::Dragon,
        ])],
        when: None,
    },
}
