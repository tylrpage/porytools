# 21: Generic card words, with Fighting Gong and Lunatone

**Blocked by:** none

**What to build:** the card words the Lucario deck's outs need, made generic so later cards
reuse them (owner, 2026-12-02), and the two cards on top of them:

- a **type** word for Pokémon and Energy filters ("Basic Fighting Energy", "Basic Fighting
  Pokémon"), taking the type as an argument;
- an **in play by name** condition ("if you have Solrock in play"), taking the name;
- a **discard cost limited to one kind of card** ("discard a Basic Fighting Energy card from
  your hand in order to use this Ability"), taking a filter;
- a **limit shared by every Ability of one name** ("You can't use more than 1 Lunar Cycle
  Ability each turn"), alongside each Pokémon's own "once during your turn".

Then **Fighting Gong** (search a Basic Fighting Energy or Basic Fighting Pokémon to the hand,
then shuffle) and **Lunatone**'s Lunar Cycle (with Solrock in play, discard a Basic Fighting
Energy from the hand to draw 3), as Draft card files for the owner's review. Rulings come from
the card-file skill's general rules: with no Solrock, no Basic Fighting Energy in hand, or an
empty deck, Lunar Cycle can't be used. With two Lunatone in play, still one Lunar Cycle a
turn (owner, 2026-12-02).

**Seams:**
- card tests: card text → actions, or a refusal with its reason.
- engine: the legal commands at node 26 of the Lucario sample include Fighting Gong.

**Acceptance criteria:**

- [ ] Each new word has a test of its own and is used by both cards where they need it.
- [ ] Fighting Gong and Lunatone pass their card tests and show as supported (Draft).
- [ ] Two Lunatone with Solrock in play: the second Lunar Cycle isn't offered.
- [ ] At node 26 of the Lucario sample, "Riolu in hand" shows a line through Fighting Gong.
- [ ] The card-file skill lists the new words.
