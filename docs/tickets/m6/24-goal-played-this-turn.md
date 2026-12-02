# 24: "Played this turn" goal part

**Blocked by:** none

**What to build:** a goal part for questions anchored on a card: the player played a Trainer
card of that name or used an Ability of that name this turn, at least N times (owner grill,
2026-12-02). With `and`, "Played Lillie's Determination and Basic Fighting Energy in hand"
asks for the odds off Lillie's, and "Played Lillie's Determination and used Lunar Cycle and
Riolu in hand" shows in its line tree whether to Lunar Cycle before or after. Spec:
`docs/solver.md`, "Goals" (the Played this turn row); `docs/replay-viewer.md`, "The goal
builder".

**Seams:**
- solver: goal + record + node → odds, on the Lillie's tiny deck against the closed form.
- page: the goal builder offers the part, its picker lists the decklist's Trainers and
  Abilities, and the goal is kept in the Study.

**Acceptance criteria:**

- [ ] A card played counts even if its effect found nothing (an Ultra Ball that missed).
- [ ] "Played Lillie's Determination and X in hand" on the tiny deck equals the closed form.
- [ ] A goal whose named card can't be played this turn answers 0% without a long search.
- [ ] The builder, the result's goal words and a Study round trip handle the part.
