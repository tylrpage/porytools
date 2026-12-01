# 10: Search speed-ups I: copies collapsed, order pruning, transposition tables

**Blocked by:** 05 First odds

**What to build:** the same answers, faster. Spec: `docs/solver.md`, "Search". All caches
live in the solver, not the engine.

- **Copies collapse:** identical cards in the same state are one option (Nest Ball, not
  Nest Ball #3 vs #7).
- **Order pruning:** independent commands are tried in one canonical order.
- **Transposition tables:** a key covers everything that can change what follows (the
  whole deck, not just its top).

**Seams:**
- solver: the same odds as without the speed-ups, over 05's oracle set and real mid-turn
  nodes. Equal transposition keys give equal legal commands.

**Acceptance criteria:**

- [ ] Every oracle test of 05 passes with the speed-ups on.
- [ ] A test over many states reached in play: equal keys give equal legal commands.
- [ ] On real mid-turn nodes, the odds equal 05's, and the timing beside 05's is written
      down.
