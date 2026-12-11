---
name: tdd
description: Test-driven development (red → green) at agreed seams. Use when building a ticket, an engine rule, a card file, or fixing a bug in porytools, in Rust (solver/) or TypeScript (web/).
---

# Test-Driven Development

Adapted from mattpocock/skills (MIT, see `../LICENSE-mattpocock-skills`).

TDD is the red → green loop. This skill is what makes the loop produce tests worth keeping:
what a good test is, where tests go, the anti-patterns, and the rules of the loop. Every
section applies on every cycle.

Read `GLOSSARY.md` so test names use the project's terms, and respect the ADRs and specs
(`docs/`) in the area.

## What a good test is

A test checks behaviour through a public interface, not implementation details. The code can
change completely; the test shouldn't. A good test name reads like a rule:
`going_first_cannot_play_a_supporter_on_turn_1`, `nest_ball_benches_a_basic`. See
[tests.md](tests.md) for examples and [mocking.md](mocking.md) for what to fake.

## Seams: where tests go

A **seam** is the public boundary a test observes behaviour at, without reaching inside.
Tests go at seams, never against internals.

**Test only at agreed seams.** A ticket names its seams (agreed with the owner in
`/to-tickets`); use those. If a ticket has none, or needs a new one, propose it to the owner
with a one-line note on what it catches and what it misses before writing tests there.

The project's seams, highest first (prefer the highest that can see the behaviour):

- **Engine**: a record (or a decklist set up into one) plus a command → the record actions
  it writes, or a rejection with a reason. Rules and card effects are tested here.
- **Fold and projection**: a record → the state at a node, or one viewpoint's projection.
- **Card file**: a small board, play the card, assert the changes (per `docs/engine.md`).
- **Import**: a Live log + decklist → a record (real logs under `solver/tests/fixtures/`).
- **Solver**: a decklist + goal → probabilities and example lines. A solver change follows
  the pillars (`docs/adr/0009-solver-pillars.md`): test the rule on more than the card that
  prompted it (another card with the same effect, another goal), since a rule that only
  passes for one card is a special case.
- **Web** (Vitest): a pure TS module's exports (parser, encoding, hypergeometric odds);
  UI only through what the page shows.

## Where expected values come from

Never from the code under test. Use an independent source:

- Card text in `cards.json`, official rules and rulings, the owner's rulings
- Real Live logs and the records the owner has checked
- Exact hypergeometric results (to check Monte Carlo and the solver)
- A worked example done by hand

When unsure what the right outcome of a card or rule is, ask the owner; don't let the test
encode a guess. Errata and owner rulings each become a test.

## Anti-patterns

- **Implementation-coupled**: tests a private function or internal struct, or checks
  through a side channel instead of the seam. The tell: it breaks on a refactor that didn't
  change behaviour.
- **Tautological**: the expected value is computed the way the code computes it, so the test
  can't disagree with the code.
- **Horizontal slicing**: all tests first, then all code. Work in vertical slices instead:
  one test → just enough code → repeat, each cycle shaped by what the last one taught.

## Rules of the loop

- **Red before green.** Write the failing test, see it fail for the right reason, then write
  only enough code to pass it. No speculative features.
- **One slice at a time.** One seam, one test, one minimal change per cycle.
- **Refactor on green, before the checkpoint.** Once a slice's tests pass, tidy what it
  touched with the tests staying green, then commit (the stop hook runs clippy / tsc /
  oxlint). Bigger restructuring waits for the milestone's `/code-review`.
- Rust: `cargo test` for the crate; after changing Rust types, it regenerates
  `web/src/game/types/`, and `npm run wasm` rebuilds the WASM.
