# 08: The missed-lines list

**Blocked by:** 05 A drawing Ability after the draw

**What to build:** the list of known missed lines and the test that fills it. Spec:
`docs/solver.md`, "Missed lines". Every kept In hand small board and real-node comparison is
run through the solver and compared with the reference search's kept odds: **above** is a
failure (it breaks soundness); **below** is a missed line, written to
`solver/tests/fixtures/missed-lines.json` for the owner's review, with where it came from, the
board and goal, the solver's odds, the reference's odds, and its state.

**Seams:**
- solver: a test over the kept reference fixtures (small boards and the real-node
  comparisons, In hand goals), no new reference runs.

**Acceptance criteria:**

- [ ] No board or node is above its kept odds.
- [ ] Every one below is listed, and the test fails when the list is out of date.
- [ ] A known one with a board that runs under a minute has a test board waiting for its
      rule.
- [ ] Reports from feedback can be added by hand in the same format.

**Added by the owner (2026-12-04)**, to spend less time checking each change:

- [ ] The wide run split by game (`GAME=`), and `STALE` replaced by each game's card-file
      fingerprint: a stale game is skipped and named, never rerun automatically.
- [ ] A review sheet for draft cards (`npm run review-sheet`): printed text beside the card
      file and its tests, to review in batches.
