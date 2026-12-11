// Shield Test Tool (TEST-40), test-only: "Prevent all damage done to the Pokémon this card is
// attached to by attacks from your opponent's Pokémon." Damage step 6 from the opponent's
// attacks only, so not the holder's self-damage (ticket M8 02).

card! {
    name: "Shield Test Tool",
    print: "TEST-40",
    review: Draft,
    tool: prevent_damage_from_attacks(),
}
