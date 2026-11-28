# 03: A first turn through a first attack with a vanilla Pokémon

**Blocked by:** 02 (Setup against the passive opponent, as a replay Sample)

**What to build:** playing on from setup: each turn's draw, playing Basics to the Bench,
the once-per-turn Energy attachment from hand, attacking with a vanilla attack, and ending
the turn, against the passive opponent. Rules layer 2 in part (`docs/engine.md`,
"Decisions").

- `startTurn` with the draw for turn (both players draw on their first turn).
- Commands: play a Basic to the Bench (up to the Bench **limit**, a query), attach a Basic
  Energy (one per turn, a query over this turn's actions), attack by position, end turn.
- Attack cost: payable from the Active's attached Energy (Colorless paid by any type).
- Going first can't attack on turn 1 (rejected with a reason).
- Damage is the attack's printed base damage, onto the opponent's Active. No Weakness,
  Resistance or modifiers yet (the placeholder has none). Attacking ends the turn.
- The passive opponent's turn: draw, then end turn.
- A small scripted driver for tests and the Sample (play a Basic, attach to the Active,
  attack when payable), so a whole game can be generated.

The setup Sample from 02 now plays through to a first attack.

**Seams:**
- Engine: node + command → actions, or a rejection with its reason.
- Queries: state → value (Energy attached this turn, Bench limit), per the state and query
  registry in `docs/game-format.md` (add rows as needed).
- Record check: every engine record passes `check`.

**Acceptance criteria:**

- [ ] A second Energy attachment in a turn is rejected (`EnergyAlreadyAttached`).
- [ ] An attack whose cost isn't met is rejected (`AttackCostNotMet`); Colorless is paid by
      any Energy.
- [ ] Going first, attacking on turn 1 is rejected (`FirstTurnGoingFirst`); going second,
      it's allowed.
- [ ] A sixth Benched Pokémon is rejected (`BenchFull`).
- [ ] Sprigatito ex's Scratch puts 20 damage on the placeholder, and the turn ends.
- [ ] The Sample plays from setup to a first attack in the replay viewer, and passes
      `check`.
