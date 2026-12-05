# 06: Attach trigger: "when you attach this card from your hand"

**Blocked by:** 01

**What to build:** the trigger point (`docs/engine.md`, Attach trigger): fires only on the
`attachEnergy` command, never on an attachment by an effect; its changes go inside the
`attachEnergy` action, choices pause inside it. Outs: an attach trigger that draws is a draw
out, one that searches is a search out (`outs.rs`, by DSL word).

Cards: Enriching Energy SSP-191 (draw 4), Telepathic Psychic Energy POR-88 (to a Psychic
Pokémon: up to 2 Basic Psychic Pokémon onto the Bench, then shuffle).

**Seams:**
- engine: Enriching attached from hand: one `attachEnergy` with 4 draws inside; attached by an
  effect (test-only attach Item): no draw.
- engine: Telepathic onto a non-Psychic Pokémon: no search; onto a Psychic one: an "up to 2"
  choice inside the action, Bench room respected.
- solver: In hand goal with Enriching Energy in hand and no Energy attached this turn: it's an
  out, and the line attaching it is valued by its draw groups, equal to the reference search
  on a small board.

**Acceptance criteria:**

- [ ] The trigger fires only from the attachment command; its changes are inside `attachEnergy`.
- [ ] Both cards have card files and are outs of their kinds.
- [ ] `docs/game-format.md`'s `attachEnergy` note matches.
