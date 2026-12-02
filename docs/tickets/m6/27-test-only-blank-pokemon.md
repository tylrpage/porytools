# 27: Test-only blank Pokémon

**Blocked by:** 26. No rush: the fast guard covers the gap until one of the cards below gets a
card file (owner, 2026-12-02).

**Why:** 26 gave the tests a blank Item and a blank Supporter, but the solver tests still use
seven real cards as blank: Kadabra (MEG-55), Alakazam (MEG-56), Hariyama (MEG-73), Solrock
(MEG-75), Riolu (MEG-76), Mega Lucario ex (MEG-77) and Risky Ruins (MEG-127), listed in
`testing::USED_AS_BLANK`. Each has an Ability or attack text with no card file yet. When one
gets a card file, the fast guard fails, and the solver tests that use it change. Writing a
card file must never break a test about something else.

**What to build:**

1. **Test-only blank Pokémon** beside the blank Trainers in `solver/src/cards/testing.rs`
   (set `TEST-`, prints no real card has): a Basic, a Stage 1 that evolves from it and a
   Stage 2 that evolves from that (for Rare Candy and the evolution goals), a second Basic,
   a Basic with a Rule Box (for Poké Pad's "without a Rule Box"), and a blank Stadium if
   Risky Ruins' test still needs one. Only the cards a test needs. Vanilla attacks only, or none;
   no Abilities. Names, HP, types and retreat as each test needs them.
2. **Move the solver tests onto them** wherever a test uses one of the seven cards only as
   a blank Pokémon (or Stadium): `src/solver/tests.rs`, `src/solver/tests/` (`goals.rs`,
   `inert.rs`, `next_turn.rs`, `sampled.rs`, `setup.rs`, `split.rs`). Real cards stay where a
   test is about that card. Expected values worked out by hand for the old decks are worked
   out again, never copied from a run; oracle comparisons (plain search, brute force, split)
   need no new values.
3. **Empty `USED_AS_BLANK`**, or keep only cards a test is about, each with a comment saying
   why. The guard stays for any later stand-in.

Not in scope: the integration tests on real Live games (`solver/tests/solver_*.rs`): their
decks are real, and they compare searches with each other, so card files change their size
but not their verdicts. `solver/src/cards/unsupported.rs` keeps its real unsupported cards
(owner, 2026-12-02).

**Seams:** the tests themselves; no behaviour of the engine or solver changes.

**Acceptance criteria:**

- [ ] No solver unit test relies on a real card having no card file; `USED_AS_BLANK` is
      empty or lists only cards a test is about, each with its reason.
- [ ] Each moved test checks the same thing as before; any hand-worked expected value is
      redone for its new deck.
- [ ] `cargo test` still runs in about the 76 s of 26.
- [ ] `docs/engine.md` ("Blank cards in tests") and the card-file skill name the new cards.
