// Piercing Test Pokémon (TEST-43), test-only. Pierce {F}, damage 10: "This attack's damage
// isn't affected by any effects on your opponent's Active Pokémon." Skips damage step 5, not
// Weakness, Resistance or prevention (`docs/engine.md`, "Modifiers"): no real card file says
// it yet. Its tests are the damage order's (`engine/damage.rs`).

card! {
    name: "Piercing Test Pokémon",
    print: "TEST-43",
    review: Draft,
    attack "Pierce": not_affected_by_effects_on_opponents_active(),
}
