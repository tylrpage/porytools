# 08: Can attack: pieces, ways and outs, with no draw

**Blocked by:** 01, 02, M6a review (10): builds on M6a's outs, requirements and draw groups

**What to build:** `docs/solver.md`, "Can attack goal (M6b)", with X already in play and the
prizes known: the goal's missing pieces (Active, Energy, nothing stopping it), their ways with
requirements and the turn's shared limits (attachment, retreat, Supporter), pruning ways a
fact of the turn rules out, outs from the ways left. Board rules: attach (one option per
distinct card by units and trigger), accelerate (effects that attach Energy, by DSL word), get
X Active (retreat paid with Energy X doesn't need, or a switching effect), which Pokémon is X
(each candidate an option). A piece with no way left: 0% at once, the piece named in the
answer.

**Seams:**
- solver: on no-draw boards (Lucario on the Bench short 1 Fighting, Active needing 1 more for
  retreat, Switch in the deck or not; two Riolu candidates; Enriching vs Basic for a {C}):
  equal to the reference search.
- solver: the owner's example: no acceleration in the decklist, so the retreat way is dropped
  and Switch is the only Active way; the outs are Switch and the searches that find it.
- solver: no switching card and no retreat way: 0%, with the Active piece named.
- solver: never above any kept small board's odds.

**Acceptance criteria:**

- [ ] Pieces and ways read card files by DSL word, never by name.
- [ ] Ways compete for the turn's limits; pruned ways make no outs.
- [ ] Equal to the reference search on the no-draw boards.
- [ ] A piece with no way gives 0% and names the piece.
