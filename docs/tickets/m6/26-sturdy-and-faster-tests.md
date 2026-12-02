# 26: Sturdy and faster tests

**Blocked by:** none. Do it before 22, which is likely to give Judge a card file.

**Why:** in M6 21, giving Fighting Gong a card file broke tests that used it as "an Item with
no card file". The fix (swapping in another real Item) then moved the samples of an estimate
test and failed a seed-dependent count, so the 10+ minute suite ran three times. Writing a
card must never break tests about other things, and the suite should run once per commit
(owner, 2026-12-02).

**What to build:**

1. **Test-only blank cards.** Made-up cards added to the card data only in tests (a blank
   Item and a blank Supporter; a vanilla Basic and others only if a test needs them), with
   prints no real card has, so no card file can claim them. Replace every real card standing
   in for "no card file": Unfair Stamp (TWM-165, in `solver/src/solver/tests.rs` and
   `solver/src/solver/tests/split.rs`, the stand-in since 21), Judge (POR-76, "Supporter with no card file"),
   Crushing Hammer (POR-71, `solver/src/solver/tests/setup.rs`), and any others a sweep finds (comments
   saying "no card file" or "blank" next to a print). Real cards stay where a test is about
   that card.
2. **Assertions that hold for any seed** (the solver tests under `solver/src/solver/tests/`,
   and `solver/tests/`). Counts with a fixed threshold that depend on what
   was sampled or how the search went: `sampled.rs` "at least 5 sampled steps", `split.rs`
   "at least 8 subproblems" (×3), `keys.rs` "more than 2000 positions met again",
   `line_tree.rs` "more than 10 lines", and any others the sweep finds (`inert.rs` "between
   >= 3", `solver_speed_ups.rs` "compared >= 20", `engine_setup.rs` "rolls > 100"). For each:
   assert what holds by construction (each case has a sampled step), or give the test its
   own fixed seed so a deck change can't move it. Check each over several seeds once.
3. **A fast guard.** A test that runs in milliseconds and fails, naming the card, if a test
   stand-in or a print the tests rely on as blank gets a card file. The card-file skill gains
   a step: before writing a card file, grep the tests for its prints.
4. **Faster runs, same tests.** A `[profile.test]` with optimization in `solver/Cargo.toml`
   (the inert tests: 248 s unoptimized, 38 s optimized). After 21, `solver/tests/solver_split.rs`
   alone took 1,880 s unoptimized: Fighting Gong and Lunar Cycle now act on its Lucario nodes;
   see whether it needs a smaller node rather than only a faster build. Measure the whole `cargo test`
   before and after, including compile time. Then, if the slowest tests still hold up the
   end of the run, try `cargo-nextest` locally and on CI.

Not in scope: shrinking decks or seeds in the oracle tests (the plain search and brute force
stay as they are: that's what makes them worth having). Marking slow tests ignored only with
the owner's say.

**Seams:** the tests themselves; no behaviour of the engine or solver changes. Every test
that passes today still passes, checking the same thing.

**Acceptance criteria:**

- [ ] No test relies on a real card having no card file; the test-only cards can't be
      claimed by a card file.
- [ ] Each threshold count listed above holds over at least 5 seeds, or is replaced by an
      assertion that holds by construction.
- [ ] Adding a card file for any real print fails at most that card's own tests and the fast
      guard, never a solver test about something else.
- [ ] `cargo test` time before and after is in `ROADMAP.md`, and CI passes.
- [ ] `docs/engine.md` or the card-file skill says how tests get a blank card.
