# 13: Goal parts: Can attack, Energy attached

**Blocked by:** 06 The Analysis tab

**What to build:** the **Can attack** and **Energy attached** goal parts, end to end. Spec:
`docs/solver.md`, "Goals"; `docs/replay-viewer.md`, "The goal builder".

- **Can attack:** Pokémon X is Active, attack Y's cost is payable from its attached Energy,
  and nothing stops it, ignoring only the going-first turn 1 rule (owner, 2026-11-30).
  Lines may retreat or switch X in. Checked when the player would attack or end the turn.
- **Energy attached:** at least N Energy of a type (or Any) on a Pokémon in play of a given
  name.
- Builder rows: Can attack picks a Pokémon name from your deck, then one of its attacks;
  Energy attached picks N, a type or Any, and a Pokémon name. Pokémon are picked by name,
  never as a card on the board.

**Seams:**
- solver: hand-made boards (a Paralyzed Active, a cost one short, a retreat that makes it
  payable, going first on turn 1).
- Replay page: the two rows.

**Acceptance criteria:**

- [ ] Going first on turn 1, Can attack still counts when everything else is ready.
- [ ] A Paralyzed or Asleep Active, or a "can't attack during your next turn" effect, fails
      Can attack.
- [ ] A line that retreats into X and attaches reaches the goal.
- [ ] Energy attached counts typed and Any Energy correctly, and matches brute force on a
      tiny deck.
