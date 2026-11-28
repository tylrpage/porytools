# 14: Pokémon Checkup

**Blocked by:** 13 (Special Conditions from attacks)

**What to build:** the end of the turn (`docs/engine.md`, "The turn and when effects end"):
"at the end of your turn" effects, then Pokémon Checkup with Special Conditions in the
rulebook's order (Poisoned, Burned, Asleep, Paralyzed) as one block, then the next turn.
No Knock Outs yet (M6): damage from Checkup piles up.

- Poisoned: 1 damage counter.
- Burned: 2 damage counters, then flip; heads, it recovers.
- Asleep: flip; heads, it wakes up.
- Paralyzed: recovers at the Checkup after its owner's next turn (the "paralysis ends"
  query, a registry row).
- The `checkup` action in the record; flips are chance (random or called).

**Seams:**
- Engine: end turn from a record node → the `checkup` action and its changes.
- Queries: paralysis ends.

**Acceptance criteria:**

- [ ] A Poisoned and Burned Pokémon gets 1 then 2 damage counters, then a flip for Burned.
- [ ] Asleep wakes on a called heads and stays on tails.
- [ ] Paralyzed given on your turn lasts through the opponent's next turn and is gone at the
      Checkup after it.
- [ ] A game with conditions passes `check` and plays in the replay viewer.
