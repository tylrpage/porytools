# 09: The In play piece: evolving toward X

**Blocked by:** 08

**What to build:** piece (a): X in play, or its Basic and the evolution chain, or Rare Candy
for a Stage 2. Ways: already in play, evolve step by step (the engine's timing rules prune a
Pokémon put into play this turn), Rare Candy, and the In hand searches (rule 2) aimed at the
chain's cards. The In play goal part (in play, Active, Bench) uses pieces (a) and (b).

**Seams:**
- solver: Riolu in play since last turn, Mega Lucario ex in the deck and a search for it:
  "Can attack Mega Lucario ex, Aura Jab" with the Energy there, equal to the reference search.
- solver: a Riolu benched this turn: its evolve way is dropped (0% when it's the only one).
- solver: a Stage 2 with Rare Candy in hand and the Stage 2 in the deck: equal to the reference.
- solver: In play "Mega Lucario ex, Active" alone and "and Rare Candy in hand".

**Acceptance criteria:**

- [ ] The evolve chain and Rare Candy are ways; rule 2 searches for the chain's cards.
- [ ] In play goals (any place) use the pieces.
- [ ] Equal to the reference search on the boards above.
