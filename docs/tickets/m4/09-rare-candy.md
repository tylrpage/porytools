# 09: Rare Candy

**Blocked by:** 04 (Evolving and retreating), 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** the evolution exception: choose 1 of your Basic Pokémon in play and put a
Stage 2 from your hand that evolves from it onto it, skipping the Stage 1. It can't be used
during your first turn or on a Basic put into play this turn. Likely a one-off hook in the
card file beside the DSL.

**Seams:**
- Per-card tests in the card file.

**Acceptance criteria:**

- [ ] Rare Candy evolves a Basic straight to its Stage 2 (e.g. Abra → Alakazam); the
      Pokémon keeps its damage and attachments.
- [ ] It's rejected on the player's first turn, on a Basic put into play this turn, and
      with no matching Stage 2 in hand (`ConditionNotMet`).
- [ ] The Pokémon counts as evolved this turn (it can't evolve again this turn).
