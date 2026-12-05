# 12: A thin may take a needed card the hand already holds enough of

**Blocked by:** none (05 and 09 done)

**What to build:** the missed line found in 09 (owner, 2026-12-04, option 1). Rule 5's thin
(`thinning_search` in `solver/src/solver/rules.rs`; `docs/solver.md`, rule 5, the third order
rule) plays a search first only when its filter passes no **useful** card in the deck: a goal
card still short, an out, or a card an out needs. A needed card counts as useful even when the
hand already holds every copy the turn can still use, so a search that could only take a
spare copy of it is never a thin.

On the small board "Lunar Cycle after Fighting Gong", "Hariyama in hand" (Solrock and Lunatone
in play; Fighting Gong, a Basic Fighting Energy and Mega Lucario ex in hand; 5 cards in the
deck), the rules use Lunar Cycle at once: 3 of 5, 66.1%. The reference plays Fighting Gong
first, taking a card out of the deck, then Lunar Cycle draws 3 of 4: 75.4%. Fighting Gong is
skipped as a thin because its filter passes the Basic Fighting Energy, which Lunar Cycle
needs, though the hand's one Energy already pays the only Lunar Cycle this turn.

The change: a needed card is useful only **while the hand is short of it**: fewer copies in
the hand than the uses still left this turn that need it (each drawing Ability in play, or a
Basic in the hand with one that rule 5 could bench and use, not yet used this turn, whose cost
takes that card; an Ability limited by name counted once). A card whose need the hand already
covers is no longer useful to the thin; it stays tracked for the draw groups (this changes
only which line is proposed, never how a line is valued). The thin's search still takes a
card that is no goal card, out or needed card when the deck has one; otherwise it may take the
spare needed card. Generic by effect: no card names.

A rule that only proposes or skips a line, so no exactness argument is needed: the new line is
valued by its own groups like any other.

**Seams:**
- solver: the kept small board "Lunar Cycle after Fighting Gong", "Hariyama": equal to the
  reference's kept 75.4% (the missed line gone from `missed-lines.json`, marked fixed by this
  ticket).
- solver: the same board with no Basic Fighting Energy in the hand: the Energy in the deck is
  still needed, so Fighting Gong isn't a thin (the line as before, equal to the reference
  search or a listed missed line).
- solver: two drawing Abilities in play that each discard a Basic Fighting Energy, one Energy
  in the hand: still short, so not a thin; with two in the hand, a thin. Each equal to the
  reference search.
- solver: node 44 and node 26 keep their odds (88.55%, 99.91%); the real nodes' missed-lines
  check passes, with any line it now finds removed from the list.

**Acceptance criteria:**

- [x] A needed card counts as useful to the thin only while the hand is short of it.
- [x] "Lunar Cycle after Fighting Gong", "Hariyama" equals the reference's 75.4%.
- [x] The boards where the need isn't covered keep the search for later.
- [x] `docs/solver.md`, rule 5's thin, says when a needed card is useful.
- [x] The missed line is marked fixed by this ticket.
