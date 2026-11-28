# 18: Searching the deck with unknown prizes

**Blocked by:** 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** deck searches when the session doesn't know every prize. Ticket 05
handles only all-seeing sessions, where the prizes are known and a search is a plain
choice among what's in the deck; a search with unknown prizes stops with
`EngineError::Unsupported`. The rules for what a player knows are in `docs/live-import.md`
("Prizes in the record, and what analysis assumes"); owner, 2026-11-28:

- **Explore from a record** (a player-view record, e.g. a Live import):
  - All six prizes filled in: the search offers exactly the deck pool (prized cards
    hidden), as today.
  - Some prizes not filled in: the unknown prizes are assumed not to be the cards searched
    for. The search offers every unseen card (decklist minus every card the record places:
    hand, play, discard, Lost Zone, filled-in prizes); the unknown prizes are whatever is
    left. Analysis shows the existing asterisk ("Assumes your 2 unknown prizes aren't the
    cards you need").
- **The solver** considers only what the player knows at that point. Before the player's
  first whole-deck search they know none of their prizes (even ones filled in later), so
  the first search starts with a **chance**: which unseen cards are in the deck and which
  are prized, with each outcome's probability over what the player knows. Rolled or
  called like any chance; then the choice among what's found. After it the prizes are
  known (`has_seen_deck`), and later searches are plain choices.

One engine step serves both: a deck search with unknown prizes is a chance over the pool's
contents, and the driver either rolls or calls it (solver) or answers with the assumption
above (Explore). The `lookAtDeck` it writes carries `contents` once they are settled.

**Seams:**
- Engine: a player-view node + a search command → its chance (possible outcomes), then the
  choice and the actions.
- Per-card tests in the card files (Ultra Ball, Poké Pad).

**Acceptance criteria:**

- [ ] From a player-view record with all six prizes filled in, Ultra Ball offers exactly
      the deck pool (a prized copy is not offered).
- [ ] With some prizes unknown, Ultra Ball offers every unseen copy of each Pokémon.
- [ ] Before the player's first search, the search is a chance whose outcomes include the
      searched card being prized, each with its probability; calling an outcome that isn't
      possible is rejected.
- [ ] After the first search, a second search in the same game is a plain choice.
- [ ] Every engine record passes `check`, as recorded and projected.
