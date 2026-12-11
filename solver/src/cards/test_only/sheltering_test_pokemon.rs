// Sheltering Test Pokémon (TEST-48), test-only: a Basic Pokémon with the Ability Shelter,
// "Prevent all damage done to your Pokémon by attacks from your opponent's Pokémon." Damage
// step 6 on each of its owner's Pokémon. On the Bench it protects the Active from elsewhere,
// so an attack that "isn't affected by any effects on your opponent's Active Pokémon" is still
// prevented; in the Active Spot it is an effect on that Pokémon, and such an attack ignores it
// ([compendium 2095](https://compendium.pokegym.net/ruling/2095/), 2025-01-16). Its tests are
// the damage order's (`engine/damage.rs`).

card! {
    name: "Sheltering Test Pokémon",
    print: "TEST-48",
    review: Draft,
    continuous: prevent_damage_from_attacks().to(your_pokemon()),
}
