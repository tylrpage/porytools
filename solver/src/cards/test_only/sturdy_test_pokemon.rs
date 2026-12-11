// Sturdy Test Pokémon (TEST-49), test-only: a Basic Pokémon with the Ability Sturdy, "This
// Pokémon takes 30 less damage from attacks (after applying Weakness and Resistance)." Damage
// step 5 held by the Pokémon itself: an effect on it, which an attack that "isn't affected by
// any effects on your opponent's Active Pokémon" ignores. Its tests are the damage order's
// (`engine/damage.rs`).

card! {
    name: "Sturdy Test Pokémon",
    print: "TEST-49",
    review: Draft,
    continuous: damage_taken(-30),
}
