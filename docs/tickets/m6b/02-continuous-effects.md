# 02: Continuous effects in the DSL; attack-cost and Retreat Cost modifiers

**Blocked by:** 01

**What to build:** the one declaration (`docs/engine.md`, "Continuous effects, Provides…"):
source (attached, Ability in play, Stadium), target by role, condition, kind. The attack cost
and Retreat Cost queries collect the effects that apply: set, then additions, then reductions
({C} unless typed), each symbol floored at 0; an attack's own cost text as a modifier sourced
by the attack. The damage done / taken, prevention, HP, Weakness/Resistance and Prize kinds
are declarable but not applied (M8). An Ability's effects apply only while it has the Ability
(04 adds removal; until then, always).

Cards: Nighttime Mine ASC-197, Air Balloon ASC-181; Mist Energy's prevention and Growing
Grass Energy's +20 HP declared.

**Seams:**
- engine: a Tera Pokémon's {C}{C} attack with Nighttime Mine in play needs 3 units, either
  player's Tera; a non-Tera's is unchanged.
- engine: Air Balloon on a Retreat Cost 2 Pokémon: retreats for free (no choice); on Retreat
  Cost 3: one unit.
- engine: a set and a reduction together (test-only cards): the set wins.
- solver: Can attack on those boards follows the modified cost.

**Acceptance criteria:**

- [ ] One declaration with source, target, condition and kind; M8's kinds declarable.
- [ ] Attack cost and Retreat Cost combine set → additions → reductions, never below 0.
- [ ] Nighttime Mine and Air Balloon have card files; Mist and Growing Grass declare their M8 parts.
- [ ] `docs/engine.md` and the registry rows match what was built.
