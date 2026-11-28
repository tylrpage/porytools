# 15: Vanilla and template generator

**Blocked by:** 03 (A first turn through a first attack with a vanilla Pokémon), 05 (Card DSL
v0 with Ultra Ball and Poké Pad)

**What to build:** the generator that writes card behaviour from `cards.json` for cards with
no hand-written file (`docs/engine.md`, "Card files"): vanilla Pokémon (attacks with only a
cost and damage, no Ability) and Basic Energy, plus one approved **template** to prove the
path (e.g. an attack whose whole text is "Draw N cards." or a condition from ticket 13).
Generated and template cards are verified.

**Seams:**
- Generator: card data → the generated card (checked over the real `cards.json`).
- Engine: a generated vanilla attack used from a record node.

**Acceptance criteria:**

- [ ] Every vanilla Pokémon in `cards.json` is supported without a hand-written file, and a
      test uses one of its attacks.
- [ ] Every Basic Energy is supported and provides its type.
- [ ] One template matches its cards by exact text and none by near-miss text.
- [ ] Hand-written card files win over generated ones.
