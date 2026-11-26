# No guesses in records

A Live log often doesn't say which copy or print a card was. The M3 format allowed a pick
flagged `guessed` with its `alternatives`, but every guess would have to be carried through
the solver and analysis as a maybe. So records hold no guesses: an import asks the player
to settle every one, showing only the options that fit the whole game, and `guessed` /
`alternatives` leave the format. Unknown prizes are allowed, because they're hidden
information (the record says "unknown"), not a pick that might be wrong.

**Considered options:** `guessed` flags with alternatives the UI could fix later; a "Not
sure" answer that keeps a guess. Both were turned down for the analysis cost.

**Consequences:** imports take more of the player's time, so inference must rule out
everything it can for certain before asking. A future source that can't settle a guess
(no one to ask) must stop rather than pick.
