# 05: First odds: "In hand" goals by the end of this turn

**Blocked by:** none

**What to build:** the solver's first number. From a node during a player's turn, how
often they end the turn with a goal made of **In hand** parts ("at least N of a card name
or group in hand", every print of the name counting), combined with `and` / `or`, playing
the best line. Spec: `docs/solver.md` ("From where, knowing what", "Goals", "Expectimax").

- The goal is checked once, at the end of the turn, when the player would attack or end
  it: a card played on the way doesn't count as in hand (owner, 2026-11-30).
- Runs on the record projected to the turn player's view, even of an all-seeing record:
  never the opponent's hand, unknown prizes or deck order. Draws from an unknown deck and
  the first search's `Prizes` chance as in 01.
- Expectimax over the engine's full legal commands: decisions take the best option, chance
  steps average over their outcomes. Exact, not sampled; no range. A rerun on the same
  inputs gives the same answer (seeded from them).
- **Multiset chance outcomes:** a draw into the hand is one outcome per set of prints, not
  per order, weighted by its chance. Without this the search can't finish even on tiny
  decks.
- Unsupported cards are blank, as the engine treats them.
- A goal that already holds at the node says so (no search).
- Write down one timing on a real mid-turn node (a real decklist, after the draw, with a
  search card in hand), with no budget yet: M6's main risk is speed, and this finds out
  early (owner, 2026-11-30).

**Seams:**
- solver: record + node + goal + horizon → odds. Expected values from oracles that share no
  code with the solver: brute force over tiny decks (about 14 cards), and the closed form
  (hypergeometric) on decks with no search cards.

**Acceptance criteria:**

- [ ] On tiny decks, the odds match brute force for several goals, including `and` / `or`.
- [ ] On a deck with no search or draw cards, the odds match the closed form.
- [ ] A line that plays the goal card doesn't reach an In hand goal for it.
- [ ] From an all-seeing record, the answer is the same as from the turn player's
      projection.
- [ ] Two runs give the same answer.
- [ ] A goal that holds at the node is reported as already true.
- [ ] The timing on a real mid-turn node is written down in the roadmap.
