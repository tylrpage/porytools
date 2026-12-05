# 16: Rule 2 searches for any kind of out

**Blocked by:** 14 (Requirement cards are outs)

**What to build:** rule 2 as the unification states it (`docs/solver.md`, "Outs", Rule 2).
A missing goal card first, as now; otherwise each search that finds a different kind of out
(an out that searches, a draw Supporter, a requirement card of an out not spent) is an option,
valued by its own line. A requirement card for an out that can't be used without it is searched
first; for one the hand meets once but not for every use left, the draw first and the search
first are both options; for a covered requirement the search is at most a thin (ticket 12).

The missed line of 12: on "Lunar Cycle after Fighting Gong" with no Basic Fighting Energy in
the hand, Fighting Gong takes the Energy, then Lunar Cycle draws (the reference's 65.4%; the
rules 0%).

A rule that only proposes lines: no exactness argument needed. Requirements are read from the
card files' scripts by DSL word, never by card name.

**Seams:**
- solver: that board, "Hariyama in hand": equal to the reference search.
- solver: two drawing Abilities that each discard a Basic Fighting Energy, one Energy in the
  hand, Fighting Gong in hand: equal to the reference search, both orders reaching the tree.
- solver: a board where a search could take an out that searches or a requirement card: both
  options in the tree with their odds, the better first.
- solver: nodes 44, 26 and 67 keep or raise their odds (never above the reference where it
  runs); the missed-lines checks pass, with any line they now find removed from the list.

**Acceptance criteria:**

- [x] Past goal cards, each kind of out a search can find is an option.
- [x] The no-Energy board and the two-Abilities board equal the reference search.
- [x] The missed line of 12 is fixed (65.42%, the reference's).
- [x] Requirements are read from the card files' scripts by DSL word; no card name or print in
      the out code.
