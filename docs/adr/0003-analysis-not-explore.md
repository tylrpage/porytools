# Analysis, not Explore

The plan was **Explore**: playing on freely from any node of a record with only legal
commands, calling draws and flips, with a cheats toolbox. porytools' purpose is to help a
player review their own games: at any node of a replay, show everything they could have known
(the public board, what can be inferred) and the odds and lines toward goals they choose. So
Explore is dropped as a mode. The replay view answers questions from the node you're on
instead: **Odds from here** gives a **line tree** (best commands, branching at each chance
step with its chance), and later compares your play with the best one (owner, 2026-11-30).

**Why:** branching far into an alternate game teaches little when the draws are unknown: a
called draw shows one future the player couldn't count on. The questions players ask when
reviewing ("could I have found Boss's Orders this turn, and how?") are odds and lines over
every outcome, which the solver gives. The engine's purpose is to let the solver enumerate
every legal line of a turn and price its chance steps; rules work follows what real turns
need, not what free play would.

**Considered options:** Explore first, then the solver on top (a long milestone of UI that
the analysis doesn't need); both as equal modes (two UIs over one engine, Explore's driving
the priorities).

**Consequences:** the test board for card review stays, as an internal page. The cheats
toolbox returns after the solver. `Session::assume()` (Explore's way to skip the prize
chance before the first deck search) is removed: the solver prices that chance. **Called**
stays only as the record's internal mark for a chance outcome chosen by the driver (a line
tree branch, a card test), never a word in the UI. The roadmap's Explore milestone becomes
**Replay knowledge** (what the player could infer, no solver), and the solver moves before
the full rules.
