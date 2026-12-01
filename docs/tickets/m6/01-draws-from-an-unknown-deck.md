# 01: Draws from your unknown deck as a chance

**Blocked by:** none

**What to build:** the solver plays a turn from the turn player's view, where their deck's
contents aren't known (prizes not yet inferred, or never named by a Live log). Today the
engine deals such a draw as unknown instances with no pause. Instead, a draw from the
player's own deck, when the session knows their decklist but not the deck's contents, is a
`Cards` chance over **only the cards drawn**; the prizes are never rolled as a hidden step
first, since later decisions would then depend on something the player couldn't see (no
clairvoyance). Settled with the owner (grill, 2026-11-30); rules in `docs/engine.md`,
"Draws from an unknown deck".

Its odds come from what the player knew at that node, from the same query as the deck list
(`own_deck`, M5 02), never from what the record learned later:
- **Known in your deck** is certainly in the deck: each copy is 1/D to be the next card
  (D = deck count).
- The rest of the deck (D − known) comes out of **Not seen yet**, which also holds the
  unknown prizes: each of those U cards is in the deck (D − known)/U of the time.
- With nothing known in the deck, that's every unseen card equally likely: 4 unseen copies
  in 41 deck + 6 prizes is 4/47.
- After the first deck search with prizes the log never names (`OwnDeck.unnamed_prizes`),
  the k unnamed prizes count as **in the deck** (owner, UX grill 2026-11-30: they never
  lower a line's odds): the solver's deck is decklist − cards seen (D + k cards), each
  equally likely to be drawn (1/(D + k)), the k prizes are blanks that match nothing, and a
  search can find any unseen card. Results will say "Includes k prizes the log doesn't
  name: the odds count them as in your deck" (the line is the solver UI's, not this
  ticket's).
- Known top and bottom cards (M5 05) still come first and last; only the pool's part is
  the chance.

Also in this ticket:
- **The search's `Prizes` chance** (M4 18) picks prizes only from Not seen yet. Today it
  picks from all unseen cards, so it can prize a card the player shuffled back from their
  hand.
- **Setup from your view.** `Session::new_game` can start a player-view record from a
  decklist alone (setup odds = node 0 of a new record): the opening hand and the mulligan
  redraws are the same draw chance, and the prizes are dealt face down with no chance step
  until a search.
- The opponent's draws (a deck whose decklist the session doesn't know) stay unknown
  instances with no pause, as now.
- A line's draws are written with their prints and `called`, as any chance outcome; no new
  record fields.

**Seams:**
- Engine: record (player view) + node → the draw's `Chance` and `Chance::probability` of
  outcomes; a called outcome writes the `draw` with its prints.
- Knowledge: `own_deck` is the one source of Known in your deck / Not seen yet for both the
  deck list and the engine.
- Record check: every engine record passes `check`.

**Acceptance criteria:**

- [ ] Before any search, with nothing known in the deck, the draw for turn pauses at a
      `Cards` chance, and a card with 4 unseen copies (41 in deck, 6 prizes) is 4/47.
- [ ] After Lillie's Determination shuffles a hand back before the first search, a
      shuffled-back card is likelier to be drawn than a Not seen yet card, per the rule
      above (hand-made record, numbers worked out by hand).
- [ ] The first search's `Prizes` chance never prizes a shuffled-back card (`NotPossible`).
- [ ] After the first search with unnamed prizes (a real Live import with the prize
      question skipped), the draw's pool is decklist − cards seen, each equally likely, and
      a search can find the last unseen copy of a card (the unnamed prizes are blanks).
- [ ] `Session::new_game` from a decklist in player view: the opening 7 and a mulligan's
      redraw are chances; the prizes are face down and the deck's contents unknown.
- [ ] The passive opponent's draws stay unknown instances with no pause.
- [ ] A called draw's record passes `check` and folds to the drawn prints in hand.
