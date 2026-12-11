// Guard Test Tool (TEST-39), test-only: "Prevent all damage done to the Pokémon this card is
// attached to by attacks." Damage step 6 from any attack, the holder's own self-damage too
// (ticket M8 02).

card! {
    name: "Guard Test Tool",
    print: "TEST-39",
    review: Draft,
    tool: prevent_all_damage_from_attacks(),
}
