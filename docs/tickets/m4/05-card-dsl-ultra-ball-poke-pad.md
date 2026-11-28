# 05: Card DSL v0 with Ultra Ball and Poké Pad

**Blocked by:** 03 (A first turn through a first attack with a vanilla Pokémon)

**What to build:** the card DSL (`card!`, one Rust file per card,
[ADR 0002](../../adr/0002-card-effects-as-rust.md), `docs/engine.md`, "Card files") with
one-shot effects, through its first two Items. The spec's example is Nest Ball, which has
rotated out of Standard; Ultra Ball and Poké Pad replace it.

- Playing an Item from hand: it goes to pending, its effect runs, then to the discard.
- DSL steps: search the deck with a filter (Pokémon; Pokémon without a Rule Box), reveal,
  put into hand, shuffle the deck. The searched cards come from the deck as the player
  sees it (a chance step over the pool, with a choice among what is found).
- A play condition: Ultra Ball needs 2 **other** cards in hand to discard (a choice);
  without them it's rejected (`ConditionNotMet`).
- The hidden-information rule (`docs/engine.md`, "Playing a card whose effect would do
  nothing"): Poké Pad can be played with no Pokémon without a Rule Box left in the deck,
  since no player can see that.
- A card file holds the effect and its tests; its review status is draft until the owner
  verifies it.

**Seams:**
- Per-card tests in the card file: a small board (built from a record with called
  outcomes), play the card, assert the choices and the changes.

**Acceptance criteria:**

- [ ] Ultra Ball with only one other card in hand is rejected (`ConditionNotMet`).
- [ ] Ultra Ball discards the 2 chosen cards, puts the chosen Pokémon into the hand,
      reveals it, and shuffles the deck.
- [ ] Poké Pad can't choose a Pokémon ex; with no Pokémon without a Rule Box in the deck it
      can still be played, finds nothing, and the deck is shuffled.
- [ ] Both cards are card files with their tests, marked draft.
