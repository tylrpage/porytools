# 09: Unknown prizes: draws and the Prizes chance grouped by outs

**Blocked by:** 05 A drawing Ability after the draw

**What to build:** answers before the player's first deck search, in place of "Not available
yet". Spec: `docs/solver.md`, "Draw groups" ("Unknown prizes"); `docs/engine.md`, "Unknown
prizes" and "Exact after seen cards go back in" (the split weights). A draw and the `Prizes`
chance group the same way, by each out kind's copies left in the deck, prized or not; the
capped `Prizes` groups of M6 23 are the start.

**Seams:**
- solver: group chances against brute force on a small board with unknown prizes.
- solver: an early real node (before the first deck search) against the reference's kept
  value: node 26 of the Lucario sample, "Riolu in hand" (moved from ticket 04, owner,
  2026-12-03; the reference never finished it, so its value needs a run with the owner's OK
  and a time estimate, or a closed form by hand).
- page: an early node answers; the Prizes step shows as a chance step.

**Acceptance criteria:**

- [ ] Group chances match brute force on a small board.
- [ ] An early real node equals the reference's kept value.
- [ ] The site answers nodes before the first deck search; "Not available yet: before your
      first deck search" is gone.
- [ ] The exactness argument is written in `docs/solver.md`.
