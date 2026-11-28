# 08: Boss's Orders

**Blocked by:** 07 (Supporters with Lillie's Determination)

**What to build:** the first card that chooses an opponent's Pokémon: switch in 1 of your
opponent's Benched Pokémon to their Active Spot.

The passive opponent has no Bench until cheats (M5), so the tests start from a record
whose opponent has real Benched Pokémon: the engine runs from any record node.

**Seams:**
- Per-card tests in the card file, from a record with an opponent Bench.

**Acceptance criteria:**

- [ ] The player chooses one of the opponent's Benched Pokémon; it becomes Active and the
      old Active goes to the Bench (its Special Conditions cleared).
- [ ] With no opponent Benched Pokémon it's rejected (`WouldHaveNoEffect`); against the
      passive opponent it's never offered.
- [ ] It counts as the turn's Supporter.
