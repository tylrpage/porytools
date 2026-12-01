# 12: Goal part: In play / Active / Bench, Stadium in play, custom groups

**Blocked by:** 07 Goals kept in the Study

**What to build:** the **In play** goal part, end to end. Spec: `docs/solver.md`, "Goals";
`docs/replay-viewer.md`, "The goal builder".

- At least N of a card name or group in play (default), Active, or on the Bench; a Pokémon
  counts by its top card only. "At least 4 Pokémon in play" is a group count. A Stadium is
  In play only.
- Checked at the end of the turn, as every part.
- The builder's In play row: card or group, N, and where. **New group** makes a custom
  group in the builder, saved in the Study with the goal.

**Seams:**
- solver: hand-made boards and tiny-deck brute force (In play mixed with In hand by `and` /
  `or`).
- Replay page: the row, New group, and the round trip of a goal with a custom group.

**Acceptance criteria:**

- [ ] "Rare Candy in hand" and "Charizard ex in play" give different answers on a board
      where Rare Candy is the way to Charizard ex.
- [ ] An evolved Pokémon counts by its top card only.
- [ ] Active / Bench / Stadium goals match brute force on tiny decks.
- [ ] A goal with a custom group survives Copy Study → paste and reruns the same.
