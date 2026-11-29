# 12: Weakness and Resistance

**Blocked by:** 03 (A first turn through a first attack with a vanilla Pokémon)

**What to build:** the damage pipeline's first steps (`docs/engine.md`, "Modifiers",
Damage): base damage, then Weakness (×2), then Resistance (−30), not below 0. Pulled forward
from M6 by the owner (2026-11-28). No Knock Outs yet (M6): tests keep damage under HP.

The passive opponent's placeholder has no Weakness or Resistance, so the tests start from a
record whose opponent has a real Active.

Test Pokémon (from `cards.json`):
- Mewtwo (SCR-59): Psychic, Weakness Darkness, Resistance Fighting. The defender.
- Sneasel (PRE-61), Claw Slash, Darkness, 20: 40 against Mewtwo.
- Gligar (PFL-49), Poison Jab, Fighting, 10: 0 against Mewtwo. Poison Jab has text
  (Poisoned), so its test waited for ticket 13's attack effects; until then Meditite
  (SCR-77, Beat, vanilla) stood in.

**Seams:**
- Engine: an attack from a record node → its `damage` change.

**Acceptance criteria:**

- [ ] Sneasel's Claw Slash does 40 to Mewtwo (Weakness).
- [ ] Gligar's Poison Jab does 0 to Mewtwo (Resistance, not below 0), and no damage
      counters are placed.
- [ ] Damage against the placeholder is unchanged.
