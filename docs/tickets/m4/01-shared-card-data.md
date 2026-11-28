# 01: Card data shared by the importer and the engine

**Blocked by:** none

**What to build:** prefactoring. Today the card data (`cards.json` entries) is read inside
the Live log importer. Make it one card-data model that the importer and the engine both
read, and add what the engine needs that the importer doesn't read yet: attack damage (as
printed, including "+" and "×" forms), Rule Box tags (ex, Mega ex), and for Basic Energy the
type it provides. The importer's behaviour doesn't change. Keep the name free of
`solver/src/cards/`, which is reserved for card files ([ADR 0002](../../adr/0002-card-effects-as-rust.md)).

**Seams:**
- The existing import tests (they must stay green unchanged: the refactor's safety net).
- Card data over the real `cards.json`: a print → the card's fields.

**Acceptance criteria:**

- [ ] The importer and the new engine code read the same card-data type; no second copy.
- [ ] Every existing import test passes unchanged.
- [ ] A test reads Sprigatito ex (`PR-SV-87`) from `cards.json`: Basic, 200 HP, Grass,
      Weakness Fire, Retreat 1, ex; Scratch costs one Colorless and does 20.
- [ ] A test reads a Basic Energy and gets the type it provides.
