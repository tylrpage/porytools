# 03: Support against the analyses offered

**Blocked by:** 02

**What to build:** ADR 0006. Each declared part names what it can affect (a value kind or a
script); one exhaustive function maps each to the goal kinds and horizons that read it;
`cards::status` reads it against the offered list (goal kinds and horizons, Rust enums
matched exhaustively, so a new one doesn't compile until its row is filled). `cargo test`
writes `card-support.json` as before. Attack text still counts (the setup horizons span your
turn 1).

Card: Brave Bangle WHT-80 (damage done, step 2): supported.

**Seams:**
- cards: Brave Bangle, Mist Energy, Growing Grass Energy are `Supported`; a test-only offered
  list with a damage goal makes them `Unsupported`.
- cards: Flutter Mane SSP-96 or another Pokémon with an attack text not in its card file stays
  `Unsupported`.
- web: `card-support.json` regenerated; no other card changes status (diff checked).

**Acceptance criteria:**

- [ ] Status is computed against the offered goal kinds and horizons; one status per card.
- [ ] Adding a goal kind or a value kind fails to compile until its reads row is filled.
- [ ] Brave Bangle has a card file and is supported.
- [ ] `docs/engine.md`'s Status section and the card-file skill describe the rule.
