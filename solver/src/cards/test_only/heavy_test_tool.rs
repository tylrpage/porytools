// Heavy Test Tool (TEST-38), test-only: "The Retreat Cost of the Pokémon this card is attached
// to is {C} more." A higher cost, which can hurt a way: attached before a shuffle only as a
// costly thin, valued both ways (#121).

card! {
    name: "Heavy Test Tool",
    print: "TEST-38",
    review: Draft,
    tool: retreat_cost(more(&[Colorless])),
}
