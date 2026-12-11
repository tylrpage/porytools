# The map of ways

After ADRs 0005 and 0008 the ways to a goal were read by five separate pieces of code
(`outs::required`, `PiecesTracked`, `BoardWays`, `WaysLeft` with `Rules::thin_costs`, and the
card-file classification `thin::change` / `lowers_for` / `free_effect`), each knowing things
the others didn't. A requirement could only be a name in play or a discard from the hand; the
Active piece's ways were a fixed list (the retreat, an unfiltered switch from a Trainer); a
way counted only when its card was in play or in the hand. Each gap was a missed line found
from one deck's report and fixed by one more rule.

Decided (owner grill, 2026-12-11, #129; the pillars are [ADR 0009](0009-solver-pillars.md)):
the solver plans on **one map**, built for each analysis question (a goal at a position).

- **A piece** is a fact: cards passing a filter, in a place (the hand, in play, the Active
  Spot, attached to a Pokémon, the discard pile), how many; or a fact of the turn ("Lunar
  Cycle not used this turn", "the retreat not used", "a Bench spot free"). A goal's pieces
  and a way's requirements are the same thing, so "requirement" is retired: a way **needs**
  pieces. The goal builder offers some kinds of piece; the map has more.
- **A way** is one effect of a card file, or one action of the game, that makes a piece true.
  It holds the pieces it needs and what it **moves** (from which place to which). Nothing
  else: two ways conflict when one moves away what the other needs, and a limit of the turn
  is a piece a way needs and makes false. Whether a way is alive (its pieces hold), unmet (one
  doesn't, but has a way) or dead (one has no way left) is worked out, never stored; **dead
  for the turn** is when the piece that failed can never hold again this turn.
- **Needs are narrowed by the piece served.** Night Stretcher takes "a Pokémon or a Basic
  Energy" back, but as a way to "Basic Fighting Energy in the hand" it needs "Basic Fighting
  Energy in the discard pile". A way that would need a piece already above it (Lunar Cycle
  discarding the Energy the goal wants in the hand) is not followed there. No depth limit
  beyond that: the decklist is 60 cards.
- **A graph of unique nodes.** One node per piece, one per way (the effect and the piece it
  serves: Night Stretcher for the Energy and Night Stretcher for Dudunsparce are two, and
  conflict over the one copy). A **lookup** gives, for each card and Ability, the pieces it
  meets and the ways it is. A drawing effect is one way to every piece that wants a card in
  the hand, with nothing under it; a card drawn is looked up, and one the lookup doesn't know
  is harmless. The draw groups keep apart exactly what the lookup knows, for ways not dead
  for the turn.
- **Every place, and the deck.** The map covers the decklist's cards wherever they are,
  counting a way whose card is still in the deck while a draw or search left could bring it
  (Solrock benched for a Lunatone still to come). An attack ends the turn, so it is never a
  way this turn.
- **The catalogue.** What each effect needs and moves is read from the card files once per
  decklist, by DSL word; the actions of the game are entered in it once, as effects. The map
  is the catalogue matched against the goal's pieces. A card is never left out of the
  catalogue for its kind.
- **The engine is asked** whether a play is valid and what a cost comes to (ADR 0009, pillar
  3), and for a card not in play yet, on a copy of the position with that card put into play
  (Nighttime Mine with a Tera Pokémon still in the deck). Whether a piece holds is read from
  the position. The graph's shape is fixed for the question; caching is added only where the
  profiler asks for it.
- **A play is free, costly or never**, by the map after it: free when every way alive before
  is still alive (made at once, no branch), costly when a way died or lost a piece but every
  piece of the goal still has a way (valued made and not made), never when a piece of the
  goal has none. This governs every play, not only thins. A path to the goal with no draw on
  it is **certain**: it is taken when it completes the goal, with nothing else valued.
- **A setting filters plays.** A thinning level, and any later setting, is a filter on which
  plays may be proposed; the map is built the same at every level.

The owner's example, "Basic Fighting Energy in the hand" with Dudunsparce in the decklist:

```
[Basic Fighting Energy in the hand]  ← the goal
   ▲            ▲              ▲                 ▲
 Night Str.   Lillie's      Lunar Cycle      Run Away Draw
 (Energy)     (a draw)      (a draw)         (a draw)
   │                                             │
[Basic Fighting Energy                    [Dudunsparce in play]
 in the discard pile]                            ▲
   ▲                                          evolve
 retreat                                         │
   │                                      [Dudunsparce in the hand] ← any draw
[… attached to the Active]                       ▲
[the retreat not used]                        Night Str. (Dudunsparce)
                                                 │
                                          [Dudunsparce in the discard pile]
```

**Considered options:** extending each of the five readers for discard-pile requirements,
filtered switches and cards not in play (every new kind of way taught five times, and they
already disagree); a tree with ways repeated under every draw (the same subtree under each
drawing effect, and no quick answer to "is this card a way"); applying every effect of every
card at every position to see what it does (the purest reading of pillar 3, far too slow);
storing what a way "takes" beside what it moves (two statements of one fact).

**Consequences:** supersedes the requirement model of ADR 0005 and the getting and board rules
of ADR 0008; outs, spent and covered are read from the map. Built as milestone M6c beside the
old solver, which stays until the map answers every goal: (1) the core with no draws, for the
goal "X is Active", with a text dump of the map and the lines; (2) draws and the range
([ADR 0011](0011-the-odds-are-a-range.md)); (3) the other goals as roots; (4) free plays and
the settings; (5) the old line rules, the five readers and the by-kind classification removed.
Every step is checked three ways on the kept nodes and small boards: the floor never above
the reference search, the ceiling never below it, and the floor never below the old solver's
odds at the same thinning level (a node that fails the last is a line the map lost, explained
before the step lands). It is a large rebuild of the most delicate part of the solver, and
whether it is faster is not known until step 2 is measured: more precise dead ways mean fewer
draw groups, a wider map means more cards tracked.
