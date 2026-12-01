# 16: Solver in Web Workers, one per core

**Blocked by:** 06 The Analysis tab

**What to build:** a query splits across one worker per core, so a turn's odds come back
sooner, with the same answer. Spec: `docs/solver.md` (introduction, "Expectimax");
`docs/ux-guidelines.md`, "Long running work never blocks the page".

- The work is split near the top of the search (the first decisions and chance outcomes)
  and combined in the page.
- Cancel stops every worker; a queued goal waits for the whole pool.

**Seams:**
- solver / web: the same odds and line tree from one worker and from many.

**Acceptance criteria:**

- [ ] On real mid-turn nodes, many workers give the same odds (and tree, once 08 lands) as
      one.
- [ ] Cancel stops all workers; the next goal then runs.
- [ ] The timing with many workers beside one is written down.
