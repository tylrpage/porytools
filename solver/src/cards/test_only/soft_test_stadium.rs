// Soft Test Stadium (TEST-36), test-only: "Each Pokémon in play takes 10 less damage from
// attacks (after applying Weakness and Resistance)." Damage taken (damage step 5), read by no
// way this turn: a Stadium that is a free thin (#120).

card! {
    name: "Soft Test Stadium",
    print: "TEST-36",
    review: Draft,
    stadium: damage_taken(-10).to(each_pokemon_in_play()),
}
