# 18: Searching the deck with unknown prizes

**Blocked by:** 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** deck searches when the session doesn't know every prize. Ticket 05
handles only all-seeing sessions, where the prizes are known and a search is a plain
choice among what's in the deck; a search with unknown prizes stops with
`EngineError::Unsupported`.

**What doesn't change:** a game the engine creates and runs (a Sample, Explore from a
decklist alone) deals the prizes at setup and knows them from then on, so its searches
offer exactly the deck pool and never a prized copy, whether or not the player has seen
their prizes yet. This ticket adds nothing there. The rules for what a player knows are in `docs/live-import.md`
("Prizes in the record, and what analysis assumes"); owner, 2026-11-28:

- **Explore from a record** (a player-view record, e.g. a Live import):
  - All six prizes filled in: the search offers exactly the deck pool (prized cards
    hidden), as today.
  - Some prizes not filled in: the unknown prizes are assumed not to be the cards searched
    for. The search offers every unseen card (decklist minus every card the record places:
    hand, play, discard, Lost Zone, filled-in prizes); the unknown prizes are whatever is
    left. Analysis shows the existing asterisk ("Assumes your 2 unknown prizes aren't the
    cards you need").
- **The solver** considers only what the player knows at that point. Its games could be
  engine-run with the prizes known, and the searches would still offer the right cards;
  the problem is its *reasoning*. If its search tree branches on the prizes at setup,
  every later decision may depend on which cards are prized (skip Ultra Ball for a card it
  "knows" is prized), which a real player can't do, so its odds come out too high. So the
  prize branch moves to where the player learns it. Before the player's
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
