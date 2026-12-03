# 23: Goal-aware chance steps

**Blocked by:** 22 Outs, worked out and shown in the result

**What to build:** exact answers on big draws by counting each chance step over the goal's
out classes instead of every set of prints (owner grill, 2026-12-02). Spec: `docs/solver.md`,
"Outs and goal-aware chance steps":

- each class's chance from the closed form (multivariate hypergeometric over the classes);
- counts the goal can't tell apart capped ("at least 1 Riolu": one or three drawn alike);
- a draw after which the goal holds, with nothing left in the effect, one outcome worth 100%;
- every card that can't change the goal or an out one class, Stadiums, Tools and Items with
  card files included once their effects can't touch the goal or its outs, so thinning is
  "how many", not "which".

Refined by the owner grill (2026-12-02, `docs/solver.md`, "Thinning grouped by count"): the
non-out class above isn't exact; non-outs are grouped by zone, then by deck counts capped by
the searches left, with no setting to turn thinning off. Done so far: live filters, harmless
Items and Stadiums, search hints (`ROADMAP.md`).

Exact only: each merge gets its "why it's exact" argument in the code and must give the same
odds as the plain search. Estimates stay the fallback.

**Seams:**
- solver: the same odds with the classes on and off over the oracle set, the real-node set
  and brute force on the tiny decks.
- timing: the real-node timing run, through the page's runner (as tickets 11 and 20).

**Acceptance criteria:**

- [ ] Every oracle, real-node and brute-force test gives the same odds on and off.
- [ ] A test where a card looks like it can't matter but does (a discard cost, a trigger, a
      Stadium that changes a rule the outs read) keeps it apart.
- [ ] Node 44 "Solrock, Riolu" of the Lucario sample comes out exact (no "About") within about
      10 s on the owner's desktop; times written in `ROADMAP.md`. (Node 26 "Riolu" moved to
      exact deck knowledge, owner 2026-12-02: its Lillie's-first draw comes before the first
      deck search, where draws count by print.)
