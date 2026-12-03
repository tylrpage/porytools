# 17: [owner + me] Performance budget

**Blocked by:** 11 Search speed-ups II · 15 Setup goals from node 0 · 16 Solver in Web Workers · 34 Sure-out groups, then the later draw

**What to build:** check the budget: a typical turn's query in seconds in the browser,
across workers (`docs/solver.md`, "Expectimax"). Time real records and decklists (mid-turn
nodes with search cards, a first search with unknown prizes, setup by turn 2) on the
owner's desktop and phone. If it fails, decide the fallback with the owner then (sampled
chance outcomes, which keep no clairvoyance; cards that act alike as one class, guarded by
a with-and-without test), and ticket it.

**Seams:** timings on real decklists, written down.

**Acceptance criteria:**

- [ ] Timings for the cases above on desktop and phone are in the roadmap.
- [ ] Either the budget holds, or the fallback is decided with the owner and ticketed.
