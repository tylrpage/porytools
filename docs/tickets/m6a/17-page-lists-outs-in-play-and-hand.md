# 17: The page lists the outs in play and in the hand

**Blocked by:** 14 (Requirement cards are outs)

**What to build:** the outs line of the replay's analysis as the unification states it
(`docs/solver.md`, "Outs", the page's outs list; ADR 0005). Besides the cards in the deck, it
shows the Abilities in play not spent, by Ability and Pokémon ("Lunar Cycle (Lunatone)"), and
the outs in the hand. Spent outs are left off; covered ones stay; no "for what". The result
says where each out is. Follow `docs/ux-guidelines.md`.

Requirements are read from the card files' scripts by DSL word, never by card name.

**Seams:**
- solver: the outs at node 44 of the Lucario sample list Lunar Cycle on the Lunatone in play
  and the hand's searches; once Lunar Cycle is used, it is gone from the list.
- web: the replay's analysis through WASM shows "Lunar Cycle (Lunatone)" and an out in the
  hand in the outs line.

**Acceptance criteria:**

- [ ] The outs line shows Abilities in play not spent and outs in the hand.
- [ ] Spent outs are left off.
- [ ] Requirements are read from the card files' scripts by DSL word; no card name or print in
      the out code.
