# Solver

How often a deck reaches a **goal** from a point in a game, and the lines that get there.
It is the heart of **analysis** in the replay view: at any node, everything the player could
have known, including the odds and lines toward goals they choose
([ADR 0003](adr/0003-analysis-not-explore.md); owner, 2026-11-30).
Runs on the game engine (`docs/engine.md`) in Web Workers. Designed with the owner on
2026-11-25/26; terms are in `GLOSSARY.md`.

## One flow

The solver always answers "odds of reaching this goal from this node". Setup odds are the
same question from node 0 of a **new record** made from the player's decklist (records
always start from a new game); there the opening hand and mulligans are chance too. So the
site has one flow, **Odds from here**, in the unified replay view, for a fresh game or any
node of a record. Record-free deck stats stay on the odds page (to be overhauled). The exact
UX is settled in a session before the solver milestone.

## From where, knowing what

- **The node you're on.** Analysis runs from whichever node of a turn the replay shows,
  start of turn or after any action of it, so the player can compare "before vs. after this
  play".
- **The turn player's knowledge only.** The solver runs on the record projected to the turn
  player's viewpoint, even when the record is all-seeing: never the opponent's hand, the
  player's unknown prizes, or deck order. On an all-seeing record (a solver line, a Sample)
  either player's turns can be analysed; on an imported Live log, only your own.
- **Horizon.** By default the goal must hold by the **end of this turn**. A later turn ("by
  your next turn") plays the opponent's turns in between as a **passive opponent** who keeps
  their real board (draw, then end turn), and the result says so: "if your opponent does
  nothing on their turn". From a decklist alone (setup odds) the horizon is "by your turn N",
  N ≤ 2, against the passive opponent as before.
- **Prizes.** Before the player's first full deck search they know none of their prizes, so
  a search starts with a `Prizes` chance (`docs/engine.md`, "Unknown prizes"); the line tree
  shows its branch ("Dragapult ex prized, 13%"). After it the player knew their prizes, and
  the engine assumes cards not filled in as prizes aren't prized.

## Goals

A goal is a combination of parts that must all hold **at the same moment**, at any point
up to the horizon (the end of this turn by default; "by your turn N" from a decklist, going
first or second).

| Part | Meaning |
|---|---|
| In hand | At least N (default 1) of a card name or group in the player's hand. |
| In play | At least N (default 1) of a card name or a **group** (as on the odds page: Pokémon, Basic Pokémon, custom groups…) **in play** (default), **Active**, or on the **Bench**. A Pokémon counts by its top card only. "At least 4 Pokémon in play" (Dipplin) is a group count. A **Stadium in play** is a place too. |
| Can attack | Pokémon X is Active, attack Y's cost is payable from its attached Energy, and nothing stops it (Paralyzed, Asleep, "can't attack during your next turn"…), **ignoring only** the going-first turn 1 rule: players know it, and they want to know whether everything else is ready. Lines may include retreating or switching X in. |
| Energy attached | At least N Energy (of given types, or any) attached to a chosen Pokémon in play ("Dragapult ex has Fire + Psychic"). |
| Knock Out | A chosen opponent's Pokémon is Knocked Out (needs the full rules: damage pipeline and KO ladder). |
| Opponent's hand | The opponent has at most N cards in hand at the end of your turn: "disrupt their hand" (Iono, Unfair Stamp, Judge…). |

- `and` / `or` combine parts (as the odds page: `(A or B) and C`). Sets of names ("Dreepy or
  Drakloak") are allowed but rare.
- **Order of work** (owner, 2026-11-30): in hand, in play (with Stadium), can attack, Energy
  attached (M6); Knock Out and opponent's hand with the full rules (M8). No "in discard".
- **Later**: prizes taken, damage dealt; goals spanning several turns ("A on turn 1, then B on turn 2"). Don't call those
  "sequences": players use *sequencing* for the order cards are played in.

## The numbers

### Before expectimax: a range

Both bounds play many sampled games (thousands of random shuffles) and count how often the
goal is reached.

- **Lower bound, "at least X%"**: a **hint policy** plays each game honestly: it sees only
  what the player would (hand, board, what they know of their deck) and decides by fixed,
  goal-aware rules (search for the missing piece first, play the draw Supporter when the
  hand lacks it, attach to the goal attacker…). A real player could play exactly this way,
  so the best play does at least this well.
- **Upper bound, "at most Y%"**: each sampled game fixes all randomness in advance (deck
  order, prizes, what every later shuffle and flip gives), and a **clairvoyant** search
  tries every line with that knowledge; the game counts if any line reaches the goal. No one
  beats a player who knows the deck order, so this is a ceiling. It overestimates where
  success depends on choosing before knowing ("Ultra Ball now, or wait for the draw?").
- **Same games for both**, so per game the ceiling is at least the floor. A narrow gap means
  the number is solid; a wide gap means hidden information or the policy's weakness
  matters for this deck.
- Both are estimates, with a margin (about ±1% at a few thousand games), shown as "about".

The UI shows "X–Y%" with a short explanation.

### Expectimax: the answer

At each of the player's decisions take the best option; at each chance step average over
what could happen given what the player knows (prizes unknown, deck order unknown after any
shuffle). The result must land inside the range, which becomes a standing test. Once it
works, the headline is the single optimal-play number, with its **line tree**; the range
stays internal.

## The line tree

The answer from a node is a **line tree**: the best command at each of the player's
decisions, branching at each chance step (a draw, a search with unknown prizes, a flip) into
its outcomes, each with its chance and its odds of reaching the goal from there. Each path
through it is a line, and opens as a branch of the record in the replay viewer (the branch's
chance nodes are marked `called` in the record; the UI never says "called", it says "if you
draw Rare Candy (34%)").

## Your play vs. best play

After the line tree (M7): for each decision the player actually made in the turn, the odds
after their choice beside the best alternative's ("You played Nest Ball first: 58%. Best:
Ultra Ball first, 66%"). One solve per decision, so it runs on request.

Validation: on decks with no search cards, sampled odds match the odds page's exact
numbers.

## Search

- The search runs over the engine's **full** legal commands, so no line is missed.
- **Copies collapse**: identical cards in the same state are one option (Nest Ball, not
  Nest Ball #3 vs #7).
- **Order pruning**: independent commands in a canonical order.
- **No macro moves.** A hand-written layer of high-level moves ("get a Charmander onto the
  Bench") would shrink the search but only find lines its vocabulary can express, silently
  underestimating odds and drifting from the engine. Instead, the same goal-aware hints
  only decide **which commands are tried first**: speed, never results. The lower-bound
  policy is built from them too.
- Multiset hands, transposition tables, dominance pruning, early exit; all caches live in
  the solver.
- A transposition key covers everything that can change what follows (the whole deck,
  not just its top). A test checks that equal keys give equal legal commands.
- **Shuffles fixed in advance** (upper bound): the nth shuffle of a game applies a
  permutation drawn from (game seed, n) to the pile in a canonical card order. Then a line
  can't get a different shuffle by playing its cards in another order. Coin flip k is
  likewise drawn from (game seed, k).
- Early exit: a sampled game whose prizes (or remaining deck) already make the goal
  impossible isn't searched.
- Oracles share no code with the solver: brute-force enumeration on tiny decks (about 14
  cards), the closed form, and seeded Monte Carlo.

## Reporting

- Results list "Unsupported cards" (treated as blank), marked inside the line tree too, and
  how many cards aren't reviewed yet (draft). The plain replay board shows no marks.
- A position that includes cheats gets an asterisk.
- Each chance branch of the line tree shows its chance ("if you draw Rare Candy: 34%"),
  worked out from what the player knew.
