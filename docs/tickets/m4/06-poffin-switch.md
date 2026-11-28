# 06: Buddy-Buddy Poffin and Switch

**Blocked by:** 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** two more Items, adding "up to N" choices, a filter on HP, putting cards
onto the Bench, switching, and the public "would do nothing" rule.

- Buddy-Buddy Poffin: search for up to 2 Basic Pokémon with 70 HP or less onto the Bench,
  then shuffle. Up to the Bench limit.
- Switch: switch the Active with 1 Benched Pokémon (clears the Active's Special
  Conditions as it moves to the Bench).
- `WouldHaveNoEffect` (owner ruling, `docs/engine.md`): Poffin with a full Bench and Switch
  with no Benched Pokémon can't be played, because both players can see it would do
  nothing.

**Seams:**
- Per-card tests in the card files.

**Acceptance criteria:**

- [ ] Poffin with a full Bench is rejected (`WouldHaveNoEffect`); with 4 Benched Pokémon it
      offers at most 1.
- [ ] Poffin can't choose a Basic with more than 70 HP; choosing 0 is allowed.
- [ ] Switch with no Benched Pokémon is rejected (`WouldHaveNoEffect`).
- [ ] Switch swaps the chosen Pokémon in and clears the old Active's Special Conditions.
