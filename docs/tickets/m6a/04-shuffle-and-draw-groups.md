# 04: Shuffle-and-draw Supporter, split into draw groups

**Blocked by:** 03 Line rules with no draw

**What to build:** a Supporter that shuffles the hand in and draws (Lillie's Determination,
Judge) inside a line, valued by **draw groups**. Spec: `docs/solver.md`, rules 3, 4 and 7 of
"The line rules", "Draw groups"; the reference part's "Thin before the shuffle" (its coupling
argument and Bench room condition) and "Sure-out groups" (the closed-form chances and Ultra
Ball's cost by count, built in M6 34, reused here).

- Rule 3: harmless plays first; each search in the hand offered **played first or kept**,
  both valued by their groups, the better kept.
- Rule 4: play the draw, split it into groups keyed by what the rules read, apply the rules
  again in each group.
- Rule 7: more draws dominate, from the hand and when a search picks a Supporter.
- Each group's line is played by the engine on one example hand.

**Seams:**
- solver: the groups of a draw on a known board: chances sum to 1 and match a brute-force
  count over the hands.
- solver: the kept small boards with a shuffle-and-draw Supporter after a first search
  ("Lillie's draw", "Lillie's draw with Ultra Ball", "blank Items before Lillie's",
  "Lillie's with Pad, Gong and Ultra Ball", "Draw 4 near an empty deck", …) against their
  kept odds. Node 26 is before the first deck search, so it moved to ticket 09 (owner,
  2026-12-03).
- solver: a board where Ultra Ball kept beats Ultra Ball played, and one the other way.

**Acceptance criteria:**

- [ ] The kept small boards with a shuffle-and-draw Supporter after a first search give
      their kept odds (node 26 moved to 09: owner, 2026-12-03).
- [ ] Group chances match brute force on a small board.
- [ ] Both Ultra Ball options are valued and the better one is the answer, decided by the
      numbers.
- [ ] Between Lillie's Determination and Judge the line plays Lillie's, with Judge's own
      card file (owner, 2026-12-03: written in this ticket, with the Effect for the
      opponent's shuffle and draw).
- [ ] Every rule that values (groups, chances, costs) has its exactness argument in
      `docs/solver.md`.
