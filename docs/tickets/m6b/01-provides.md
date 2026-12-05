# 01: Provides: Energy units pay attack and Retreat Costs

**Blocked by:** nothing (goes before the M6a review, owner 2026-12-05)

**What to build:** the `energy_provided(card, pokémon)` query (`docs/engine.md`, "Continuous
effects, Provides…"): a list of units, each a set of types, from the card file for Special
Energy and the type for Basic Energy. `cost_met` becomes a matching of units to symbols;
`retreat_energy` and the `RetreatCost` choice use units and offer only minimal covering sets;
the Energy attached goal part counts units for a type and cards for Any. A card-file word for
"provides" (with a condition slot, unused by these two cards).

Cards: Mist Energy TEF-161 (provides {C}; its prevention declared in 02, blank until M8),
Growing Grass Energy POR-86 (provides {G}; +20 HP declared in 02).

**Seams:**
- engine: Riolu SCR-81 Punch ({F}{C}) with Basic Fighting + Mist Energy: attack legal; with
  Mist Energy alone: `AttackCostNotMet`.
- engine: Retreat Cost 1 with a test-only 2-unit Energy and a Basic attached: the choice offers
  each card alone, never both; Retreat Cost 2 with the same: only the 2-unit card (the Basic
  alone doesn't cover it, and both together aren't minimal).
- solver: Energy attached "Grass ≥ 1" holds with Growing Grass Energy, "Fighting ≥ 1" doesn't
  with Mist Energy, "Any ≥ 2" counts both cards.

**Acceptance criteria:**

- [ ] Attack costs and Retreat Costs are paid by units; Special Energy provides from its card file.
- [ ] `RetreatCost` offers only minimal covering sets of cards.
- [ ] Energy attached counts units by type, cards for Any.
- [ ] Mist Energy and Growing Grass Energy have card files (review: draft).
- [ ] `docs/game-format.md`'s Energy provided row matches what was built.
