# 14: Next turn

**Blocked by:** 06 The Analysis tab

**What to build:** the **Next turn** horizon. Spec: `docs/solver.md`, "From where, knowing
what"; `docs/engine.md`, "Cheats and the passive opponent"; `docs/replay-viewer.md`, "The
goal builder" and "A result".

- The opponent's turn in between is played by a **passive opponent** who keeps their real
  board: draw, then end turn, with Pokémon Checkup between turns as always (owner,
  2026-11-30). Then the player's next turn, with its draw as a chance.
- The goal is checked at the end of the player's next turn.
- The builder's horizon: **This turn** (default) or **Next turn**, which adds the line "If
  your opponent does nothing on their turn"; the result says it too.

**Seams:**
- solver: a goal reachable only next turn; Poison damage at Checkup changing the answer.
- Replay page: the horizon choice and its line.

**Acceptance criteria:**

- [ ] A goal that needs next turn's draw gets its odds with Next turn and fails with This
      turn.
- [ ] Checkup runs between the turns (a Poisoned Pokémon of yours with little HP left is
      Knocked Out before your next turn).
- [ ] The opponent's real board stays as it was; they play nothing.
- [ ] The builder and the result show "If your opponent does nothing on their turn" with
      Next turn only.
