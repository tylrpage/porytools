# 14: Requirement cards are outs

**Blocked by:** none

**What to build:** the prefactor for "outs are ways with requirements" ([ADR
0005](../../adr/0005-outs-are-ways-with-requirements.md), `docs/solver.md`, "Outs"). The outs
at a position include, as a kind of out of their own, the cards that meet an unspent out's
unmet requirement of a kind or name (the Basic Fighting Energy Lunar Cycle discards while
Lunar Cycle can still be used, Solrock while none is in play). The separate list of needed
cards goes; everything that read it (the draw groups, rule 6's spare cards, ticket 12's thin
and its covered test) reads the outs of that kind instead. The page's outs line shows them
like any other out, with no "for what". No odds change anywhere: this ticket only moves
"needed" into the outs.

Requirements are read from the card files' scripts by DSL word (a condition on a name in play,
a cost with a filter, a cost by count, a once-a-turn limit), never by card name.

**Seams:**
- solver: the outs at a position: the Energy is an out while Lunar Cycle lacks one and can
  still be used, and not once Lunar Cycle is used; a cost by count (Ultra Ball's discards)
  makes no card an out.
- solver: the kept small boards, nodes 44 (88.55%), 26 (99.91%) and 67 (34.09%) keep their
  odds; the small boards' speed-up checks (the reference search) still give the kept odds.
- web: the replay's analysis shows the Energy in the outs line.

**Acceptance criteria:**

- [ ] The result's outs include requirement cards as their own kind; the needed list is gone.
- [ ] Every odds test passes unchanged.
- [ ] The outs line on the page shows requirement cards.
- [ ] Requirements are read from the card files' scripts by DSL word; no card name or print in
      the out code.
