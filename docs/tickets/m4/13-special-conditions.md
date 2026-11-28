# 13: Special Conditions from attacks

**Blocked by:** 04 (Evolving and retreating), 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** attacks that give Special Conditions, and what each condition stops, per
the rulebook. Pulled forward from M6 by the owner (2026-11-28); Pokémon Checkup is
ticket 14.

- An attack effect puts a condition on the opponent's Active. Asleep, Confused and
  Paralyzed replace each other; Poisoned and Burned stack with them.
- Asleep and Paralyzed: can't attack or retreat. Confused: attacking flips a coin first
  (chance); tails, the attack does nothing else and the Pokémon puts 3 damage counters on
  itself.
- Evolving or moving to the Bench clears all of them.

Test Pokémon (from `cards.json`), each with an attack whose only text gives a condition:
- Gligar (PFL-49), Poison Jab: Poisoned.
- Fuecoco (SSP-29), Heat Burn: Burned.
- Exeggcute (30C-1), Hypnosis: Asleep.
- Zeraora (TEF-57), Shocking Knuckle: flip a coin, heads Paralyzed (chance).
- Mr. Mime (TEF-63), Eerie Wave: Confused.

**Seams:**
- Per-card tests in the card files (the attacks' effects).
- Engine: rejections for attacking or retreating while Asleep or Paralyzed.

**Acceptance criteria:**

- [ ] Each test Pokémon's attack gives its condition; Zeraora's only on a called heads.
- [ ] Asleep then Confused leaves only Confused; Poisoned and Burned stay with it.
- [ ] An Asleep or Paralyzed Active can't attack or retreat, each with a reason.
- [ ] A Confused attack on a called tails places 3 damage counters on the attacker and does
      nothing else.
- [ ] Retreating or evolving clears the conditions.
