# 28: Bound pruning

**Blocked by:** none. Before 23 (owner, 2026-12-02): it may do more for node 26 than grouping
the draws, and 23's timings should be measured with it on.

**Why:** a decision stops trying commands only when one reaches the goal for sure. At node
26 of the Lucario sample ("Riolu"), Fighting Gong first is worth 99.9%, so the search still
counts every 8-card draw of Lillie's Determination to prove it's worse. The owner asked for
lines known to be worse to be skipped. The skip has to be exact: a "a search beats a draw"
rule isn't (Lillie's can draw two goal cards, or other outs).

**What to build:** `docs/solver.md`, "Search", **Bound pruning** (planned): a new
`SpeedUps::bound_pruning`. A command is dropped once its upper bound can't beat the best
command found so far; chance steps count outcomes in order and stop when the outcomes that
miss make up too much of the chance; the bound reaches into nested decisions and chance
steps. A value cut short returns its lower bound and is never stored in the transposition
table. Hints put commands that bring a goal card with certainty first.

**Seams:**
- solver: the same odds with bound pruning on and off over the oracle set, the real-node
  set and brute force on the tiny decks (as every speed-up); positions searched, fewer.
- timing: node 26 "Riolu" and node 44 "Solrock, Riolu" through the real-node timing run,
  with and without it.

**Acceptance criteria:**

- [ ] Every oracle, real-node and brute-force test gives the same odds with it on and off.
- [ ] The line tree is unchanged by it on the real-node set (same best commands and odds).
- [ ] A cut-short value is never read back from the table as exact (a test that would see
      the wrong odds if it were).
- [ ] Node 26 "Riolu" searches fewer positions with it on; the counts and times go in
      `ROADMAP.md`. Whether it comes in under the budget alone is measured, not required.
