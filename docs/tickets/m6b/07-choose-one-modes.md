# 07: "Choose 1" modes

**Blocked by:** 02

**What to build:** a DSL word offering a card's modes as a choice (the "Choose 1" gap in
`docs/card-gaps.md`), each mode a script; a mode that would do nothing isn't offered (the card
rule on effects that would do nothing). The line rules see each mode as its own effect.

Card: Kieran PRE-113 (switch your Active with a Benched Pokémon; or +30 this turn to the
opponent's Active ex and V, declared damage done, applied in M8).

**Seams:**
- engine: Kieran with a Bench: both modes offered; with no Bench: only the damage mode.
- cards: Kieran is supported (03's rule: its +30 isn't read by any offered goal).

**Acceptance criteria:**

- [ ] The modes word exists, documented in `dsl.rs` and the card-file skill.
- [ ] Kieran has a card file.
