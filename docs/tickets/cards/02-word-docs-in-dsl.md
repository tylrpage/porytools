# 02: Each DSL word documented once, in `dsl.rs` and the skill's table

**Blocked by:** none

**Why:** a word was documented in up to four places (`docs/engine.md` "Card files", the
card-file skill's table, `docs/game-format.md`, `docs/card-gaps.md`), each written and kept
in step by hand. From 2026-12-05 a new word is documented in two: its doc comment in
`solver/src/cards/dsl.rs` (the text it means, its choices, when it would do nothing) and
one row in the card-file skill's table. This moves the existing words to the same system.

**What to build:**
- Each word in `dsl.rs` has a doc comment saying the card text it means, its choices
  (kind, options, min–max, none when there's one option), the changes it writes, and when it
  would do nothing (`WouldHaveNoEffect`) or can't be played (`ConditionNotMet`). Move that
  detail from `docs/engine.md` where the comment lacks it.
- `docs/engine.md` "Card files" keeps the general rules (scripts, costs, conditions, the
  "would do nothing" rule, unknown prizes, draws from an unknown deck, templates, coin flips
  in attacks) and the owner rulings that are general rules; the per-word list becomes one
  line pointing to `dsl.rs` and the skill's table. A ruling about one card stays in that
  card's file.
- The skill's table lists every word (filters, counts and Ability words included), one row
  each, with the card that added it.
- `docs/game-format.md` keeps only what it owns (changes, queries in the registry).

**Seams:** docs only; `cargo doc` builds `dsl.rs` with no broken links.

**Acceptance criteria:**

- [ ] Every public function in `dsl.rs` has a doc comment as above.
- [ ] `docs/engine.md` has no per-word list; nothing it dropped is lost (each fact is in
      `dsl.rs`, the skill, or a card file).
- [ ] The skill's table has a row for every word in `dsl.rs`.
