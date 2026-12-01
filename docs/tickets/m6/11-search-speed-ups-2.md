# 11: Search speed-ups II: hints order the search, dominance pruning, early exit

**Blocked by:** 10 Search speed-ups I

**What to build:** the same answers, faster still. Spec: `docs/solver.md`, "Search".

- **Hints order the search:** goal-aware hints decide only which commands are tried first
  (speed, never results; no macro moves).
- **Dominance pruning:** a command that can't do better than one already tried is skipped.
- **Early exit:** a position whose remaining cards already make the goal impossible (or
  certain) isn't searched further.

**Seams:**
- solver: the same odds as without them, over the oracle set and real mid-turn nodes.

**Acceptance criteria:**

- [ ] Every oracle test passes with these on.
- [ ] Turning the hints off changes the time, never the odds.
- [ ] On real mid-turn nodes, the odds equal 10's, and the timing is written down.
