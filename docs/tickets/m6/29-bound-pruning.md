# 29: Bound pruning (only when measured)

**Blocked by:** 28 and 34 (which replaced the rest of 23). Built only if their timings show it's needed (owner grill,
2026-12-02).

**Why:** the ceiling stop (28) ends a decision only when a command reaches the position's
ceiling. Where none does ("Solrock, Riolu": Fighting Gong finds one card, the other may need a
draw), every command is still searched in full to prove it's worse.

**What to build:** `docs/solver.md`, "Search", **Bound pruning**, with the owner's answers
there: a new `SpeedUps::bound_pruning`; the bound reaches through every nested decision,
choice and chance step; values cut short never stored in the transposition table; on below
sampled steps with the samples' shares as weights; under a bound, outcomes with fewest outs
first, then likeliest. Across workers, the combine step treats an unanswered subproblem as
unknown between 0 and 1, keeps one only while it could still change the best command, and the
page reruns it after every answer.

**Seams:**
- solver: the same odds with it on and off over the oracle set, the real-node set and brute
  force on the tiny decks; the same answers split and whole.
- timing: the real-node timing run, natively and through the page's runner.

**Acceptance criteria:**

- [ ] Every oracle, real-node, brute-force and split test gives the same odds on and off.
- [ ] The line tree is unchanged by it.
- [ ] A cut-short value is never read back from the table as exact (a test that would see
      the wrong odds if it were).
- [ ] Positions and times on the real nodes, with and without it, in `ROADMAP.md`.
