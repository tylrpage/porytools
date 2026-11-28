# 16: Unsupported cards and the support and review status on the site

**Blocked by:** 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** cards without an effect still play, as blank, and the site shows which
cards are which (`docs/engine.md`, "Status: support and review", "Unsupported cards").

- Rust: the per-kind behaviour of unsupported cards: Items and Supporters play and do
  nothing (a Supporter still counts for the turn); Pokémon play, evolve, retreat and take
  damage but can't attack or use an Ability; Tools and Stadiums attach or play and do
  nothing; Special Energy attaches (using the turn's attachment) and provides nothing.
- The site's card data says, per card, whether it is **supported** and its **review**
  (verified or draft).
- `web/`: the replay viewer marks unsupported cards (board and log) and shows "Not yet
  reviewed" in a draft card's close-up. No warning on the board for drafts. Read
  `docs/ux-guidelines.md` first.

The Rust half and the `web/` half can run in parallel sessions once the status exists in
the card data.

**Seams:**
- Engine: an unsupported card from a record node → actions, or a rejection with a reason.
- Replay viewer (Vitest): the marks and the close-up text.

**Acceptance criteria:**

- [ ] An unsupported Supporter plays, goes to the discard, and blocks a second Supporter.
- [ ] An unsupported Pokémon's attacks and Ability aren't offered, with a reason.
- [ ] An unsupported Special Energy uses the attachment for the turn and pays no cost.
- [ ] The replay viewer marks an unsupported card, and a draft card's close-up says "Not
      yet reviewed".
