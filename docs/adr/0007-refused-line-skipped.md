# A refused line is skipped, not an error

When the engine refuses a step of a line the line rules proposed (a command, a choice's
answer: too few picks, no options, not an option; a draw group's example hand; an engine stop
mid-line), that line is **skipped**: dropped where it meets the other options of a decision,
the goal's other alternatives, or the other groups of a draw, and the analysis carries on
(ticket M6a 18). A draw group left with no line is unreached: worth 0. Before, any refusal
failed the whole analysis, and each one was fixed by hand as players reported it, which grows
with every card and goal kind.

**Why it is sound:** a line's odds are exact for that line, and the answer is the best line
proposed. Dropping a line can only lower the answer, never over-claim; at worst the dropped
line was the best, which is a missed line ([ADR 0004](0004-line-rules-not-exhaustive-search.md)),
already an accepted, tracked outcome. A group worth 0 is a lower bound for the same reason. A
draw group with chance 0 adds nothing, so it is skipped silently wherever groups are played.

**What stays an error:**
- Every line refused at the root (the whole goal, or a decision or draw on the way with every
  option or group refused, up to the root): 0% would be a false answer, not a low one.
- `NotExact`: skipping could make the odds wrong, not just low.
- `TooBig`, as before.

An engine stop in the middle of a line (an effect reaching into an empty unknown deck: a zero
state like the chance-0 group) is skipped as a refusal is, by the same argument: the line is
dropped, never valued.

**Skips are seen:** each skip is recorded on the answer (the card, the step, the engine's
reason, deduplicated). The page shows a quiet note by the odds ("1 line couldn't be checked:
the odds may be low") and "Report issue" carries the skips. CI runs the line rules over every
turn node of the imported Live games within a small cap and fails on any skip or error other
than Too big (save a short list of known cases to fix), so new cards and goals hit refusals in
tests, not in front of players.

**Considered options:** keep refusals as errors and fix each one (the whack-a-mole above);
skip without telling the player (the odds would be low with no sign why, and reports wouldn't
carry the cause).

**Consequences:** a refusal is no longer visible as a failed analysis, only as the note and in
reports, so the CI sweep is what keeps them rare.
