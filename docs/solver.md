# Solver

How often a deck reaches a **goal** from a point in a game, and the lines that get there.
Runs on the game engine (`docs/engine.md`) in Web Workers. Designed with the owner on
2026-11-25/26; terms are in `GLOSSARY.md`.

## One flow

The solver always answers "odds of reaching this goal from this node". Setup odds are the
same question from node 0 of a **new record** made from the player's decklist (records
always start from a new game); there the opening hand and mulligans are chance too. So the
site has one flow, **Odds from here**, in the unified replay view, for a fresh game or any
node of a record (including Explore branches). Record-free deck stats stay on the odds page
(to be overhauled). The exact UX is settled in a session before the solver milestone.

## Goals

A goal is a combination of parts that must all hold **at the same moment**, at any point
up to the end of **your turn N** (going first or second).

| Part | Meaning |
|---|---|
| In play | At least N (default 1) of a card name or a **group** (as on the odds page: Pokémon, Basic Pokémon, custom groups…) **in play** (default), **Active**, or on the **Bench**. A Pokémon counts by its top card only. "At least 4 Pokémon in play" (Dipplin) is a group count. |
| Can attack | Pokémon X is Active, attack Y's cost is payable from its attached Energy, and nothing stops it (Paralyzed, Asleep, "can't attack during your next turn"…), **ignoring only** the going-first turn 1 rule: players know it, and they want to know whether everything else is ready. Lines may include retreating or switching X in. |

- `and` / `or` combine parts (as the odds page: `(A or B) and C`). Sets of names ("Dreepy or
  Drakloak") are allowed but rare.
- **v1** adds, in order: **in hand** ("Boss's Orders in hand"), **Energy attached**
  ("Dragapult ex has Fire + Psychic"), **in discard** ("8 Energy in discard").
- **Later** (with the full rules and mid-game analysis): prizes taken, KOs, damage dealt;
  goals spanning several turns ("A on turn 1, then B on turn 2"). Don't call those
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
works, the headline is the single optimal-play number, with a best line and a few
alternative lines (as records, opened in the replay viewer); the range stays internal.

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

- Results list cards treated as blank (unsupported) and how many cards aren't reviewed yet
  (draft).
- A position that includes cheats gets an asterisk.
- In Explore, a called outcome shows its chance ("drawing Rare Candy here: 34%"), worked out
  from what the player knew.
