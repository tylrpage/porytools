# The odds are a range that narrows

ADR 0004 promised one number per line: sound (never above what the line really gets), not
complete, with "no estimates, no sampling". A goal too large for the position budget gets no
number at all ("Too big for now"). The map of ways ([ADR 0010](0010-the-map-of-ways.md))
reaches further than the line rules did (every place, cards still in the deck), so more goals
would be too big, and most of that size is in ways and draws that barely move the answer.

Decided (owner grill, 2026-12-11, #129): the answer is a **range**, from a **floor** to a
**ceiling**, that narrows as the solver works.

- **The floor** is the best odds over what was explored: never above the truth. **The
  ceiling** is never below it (`ceiling.rs` already gives one from where the goal's cards may
  be). They meet when everything was explored.
- **Easing is only by leaving work out**: a way not followed, a draw group not valued. A way
  not followed is never played, so the cards only it reads count as harmless and the odds stay
  exact for the lines tried. **No sampling**, as before.
- **One ranking.** Ways and draw groups still open are ranked together by how much they could
  still move the answer: the chance of reaching them times the gap between floor and ceiling
  there. A 90% group comes before a 10% one; the most likely path to the goal comes first, a
  path with no draw on it having chance 1. The solver always works on the top one.
- **It stops** when the range is narrower than a set width, 1 percentage point to start with,
  or at the position budget. Later the page may show the number at that width and keep
  refining in the background.
- **The thinning levels stay.** They are the player's choice of what to give up for the best
  odds, not a size control; the range is "the best odds within what you allowed".
- **The page** shows the range when the two differ, and what was left out. Internally always;
  how much of it a player sees can change.

**Considered options:** sampling big chance steps (M6 20, removed by ADR 0004: an "About"
number on most real goals, and nothing sound to say about it); following ways nearest the goal
first with the budget as the cut (no account of how likely a draw group is); a rule that
estimates each way's worth and drops the smallest (hard to get right, and the ranking does it
from numbers the solver already has).

**Consequences:** amends ADR 0004's "what the number promises": the floor keeps the old
promise, the ceiling is new, and a missed line is still a line the map doesn't hold. Late in a
game, with fewer ways and smaller draws, the range closes fully. The width is a number to
tune once real runs exist. Built as step 2 of M6c, early, so results can be tested from the
start.
