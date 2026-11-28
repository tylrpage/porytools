# 04: Evolving and retreating

**Blocked by:** 03 (A first turn through a first attack with a vanilla Pokémon)

**What to build:** the rest of rules layer 2's core commands, shown with a vanilla Stage 1
line in the Sample.

- Evolve: a Stage 1 onto the Basic it evolves from (Stage 2 onto Stage 1). Not on either
  player's first turn, not on a Pokémon that came into play this turn, and not on one that
  already evolved this turn. The Pokémon keeps its identity, damage, Energy and Tools;
  evolving clears Special Conditions (`docs/engine.md`, "Pokémon in play").
- Retreat: once per turn, pay the Retreat Cost by discarding that much Energy from the
  Active (a choice of which), then choose a Benched Pokémon to become Active. Moving to the
  Bench clears Special Conditions.

**Seams:**
- Engine: node + command → actions, or a rejection with its reason.
- Queries: "turn a Pokémon came into play / last evolved", "retreated this turn" (registry
  rows in `docs/game-format.md`).

**Acceptance criteria:**

- [ ] Evolving on the player's first turn, on a Pokémon put into play this turn, or twice
      in one turn is rejected, each with its own reason.
- [ ] Evolving onto the wrong Basic is rejected.
- [ ] Retreating twice in a turn is rejected; retreating without enough Energy is rejected
      (`RetreatCostNotMet`); with no Benched Pokémon it isn't offered.
- [ ] Retreat discards exactly the chosen Energy.
- [ ] The Sample includes an evolution and a retreat, and passes `check`.
