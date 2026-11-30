# 06: The importer records tops and bottoms again

**Blocked by:** 05 (Known deck top and bottom in the fold and engine)

**What to build:** PTCG Live imports put cards on a deck's top or bottom where the game did,
instead of into the pool: Recon Directive's other card, Ruler's Roar's rest, Ciphermaniac's
Codebreaking, and looks that put cards back. Special Red Card's hand still goes to the pool
for now (M3.5). The deck list's Top / Bottom groups and a known top card face up on the pile
then show them, until the next shuffle. Spec: `docs/live-import.md` (update its unlogged
changes note for Recon Directive's bottom card).

**Seams:**
- Importer: real Live log → record, with the deck's top and bottom checked at the node after
  each of these cards, and every imported record passing `check`.

**Acceptance criteria:**

- [ ] A real log with Recon Directive imports with the other card on the bottom; a later
      shuffle returns it to the pool.
- [ ] A real log with Ruler's Roar (or a hand-made one if the test set has none) imports
      with the rest on the bottom.
- [ ] A real log with Ciphermaniac's Codebreaking imports with both cards on top, drawn
      first.
- [ ] Special Red Card still imports into the pool.
