# 03: Line rules with no draw: search for what's missing

**Blocked by:** 01 The site runs one search per goal

**What to build:** the line-rule solver, end to end, for In hand, this turn, with the prizes
known (after the player's first deck search). Spec: `docs/solver.md`, "Line rules and draw
groups": "What the number promises", "Outs", rules 1, 2 and 6 of "The line rules", "Running
it". It replaces the reference search on the site:

- Rule 1, the goal already holds; rule 2, search for what's missing with its fixed
  preference (no cost before a cost, then the narrowest filter); rule 6, costs by count
  (a discard never takes a goal card, an out, or what an Ability still to use needs).
- The engine plays every step of the line; a step it refuses is an error naming the card and
  the step, never a value.
- **Not considered**: a card with a card file whose effect no line rule classifies is never
  played and is listed beside the outs (and fills the feedback JSON's `notConsidered`).
- The position cap, "Too big for now" past it.
- The answer is one line in today's line tree shape (ticket 07 changes the shape).
- Before the player's first deck search the answer reads "Not available yet: before your
  first deck search", with no run and no Know a better line? (owner, 2026-12-03; ticket 09
  answers those).

**Seams:**
- solver: board + goal → odds and line. Expected odds are the reference search's kept values
  on small boards with no draw; no new reference run over a minute.
- solver: an unclassified card (the test kit's Unclassified Item) → listed, never played.
- page: the number with "Best line porytools found", the outs and Not considered.

**Acceptance criteria:**

- [ ] "Riolu in hand" with Fighting Gong and Ultra Ball in hand: the line takes Fighting Gong
      (no cost, narrower filter; owner, 2026-12-03), 100%.
- [ ] Every kept small board this ticket's rules cover gives the reference's kept odds.
- [ ] A refused step is an error with the card and the step.
- [ ] The Unclassified Item is listed under Not considered and never played.
- [ ] A node before the first deck search shows "Not available yet: before your first deck
      search".
- [ ] The site shows the new solver's answer for In hand, this turn.
