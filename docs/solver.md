# Solver

How often a deck reaches a **goal** from a point in a game, and the lines that get there.
It is the heart of **analysis** in the replay view: at any node, everything the player could
have known, including the odds and lines toward goals they choose
([ADR 0003](adr/0003-analysis-not-explore.md); owner, 2026-11-30).
Runs on the game engine (`docs/engine.md`) in a Web Worker. Terms are in `GLOSSARY.md`.

Since M6a ([ADR 0004](adr/0004-line-rules-not-exhaustive-search.md), owner grill
2026-12-03) the solver follows **line rules** and values chance steps by **draw groups**
("Line rules and draw groups" below). The exhaustive expectimax of M6 stays in the crate only
as the tests' reference ("Reference search (tests only)", at the end); the site doesn't run
it. Where the sections before "Line rules and draw groups" describe what the expectimax built
(Next turn, setup goals), that is what the reference search does; line rules take each goal
kind over in turn.

**Next: the map of ways** (M6c; decided, to build; owner grill 2026-12-11, #129). The line
rules below become one map that every part of the solver reads, and the answer becomes a
range: "The map of ways" below, [ADR 0009](adr/0009-solver-pillars.md) (the pillars all solver
work follows), [ADR 0010](adr/0010-the-map-of-ways.md), [ADR 0011](adr/0011-the-odds-are-a-range.md).
Until it has taken over, the sections on line rules describe the solver the site runs.

## One flow

The solver always answers "odds of reaching this goal from this node". Setup odds are the
same thing asked from node 0 of a **new record** made from the player's decklist (records
always start from a new game); there the opening hand and mulligans are chance too. So the
site has one flow, **Odds from here**, in the unified replay view, for a fresh game or any
node of a record. Record-free deck stats stay on the odds page (to be overhauled), which
links into it. The UX (start screen, Analysis tab, goal builder, line tree, Studies and
notes) is `docs/replay-viewer.md`, "Analysis, Studies and notes" (owner, 2026-11-30).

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
- **The opponent's choices** (owner, 2026-12-01): when the engine asks the opponent to choose
  during the search (a card's effect, or promoting after a Knock Out at Checkup), the player
  doesn't choose for them: each allowed answer is a chance outcome, all equally likely, and
  the line tree shows it as a chance step ("Your opponent's choice").
- Built (M6 14): **Next turn** (`Horizon::NextTurn`). The search plays this turn's commands,
  ending the turn included, then the engine's turn change (Checkup, with Knock Outs from it;
  the passive opponent's draw and end turn; Checkup again), then your draw for turn as a
  chance, then next turn's commands up to the goal check. Expectimax over that whole tree is
  what keeps it free of clairvoyance: this turn's plays, and when to end it, are a decision
  taken before the draw's chance node, so they can't depend on what you draw. Narrow for now
  (until M8's damage rules): attacking isn't tried this turn, only ending it; Prize cards you
  take for a Knock Out (at Checkup, or by a played card or Ability) go to your hand unseen
  and never count toward the goal (owner, 2026-12-10; the session's `take_prizes_unseen`,
  so the odds can only come out low; the solver doesn't consider prize cards taken
  mid-turn, owner 2026-12-11, and their rule for when it does is in `docs/engine.md`,
  "Turns"; a take that needs a prize the record knows still stops it); a game that
  ends before the goal check (no Pokémon left, the opponent's last prize) doesn't reach the
  goal; a goal true at the node isn't "Already true" by next turn (Checkup can undo it).
- Built (M6 15): **By your turn 1 / 2** (`Horizon::YourTurn1`, `YourTurn2`) from node 0 of a
  new game or an import's setup nodes, the player being the record's viewer, against the
  passive opponent from the start. Who goes first is the record's (an import's choice, even
  at nodes before it), else `Going` per goal (refused when it contradicts the record); the
  search plays the coin flip and the choice to match, since how it was decided changes
  nothing after. The opening hand and mulligan redraws are chances with multiset outcomes;
  the mulligans are averaged out exactly: a redraw is the same chance from the same deck and
  nothing else changes for the player, so v = Σ_basic p·v(hand) / P(Basic), with no line
  ever taking a mulligan (`Search::outcomes`, "Mulligans"), so the line tree starts at the
  hands with a Basic. Setup goals return a line tree like any goal (`line_tree_going`, WASM
  `line_tree` with `going`). Narrowest assumptions, marked: the
  passive opponent never mulligans (so your hand never gets extra draws); both players
  draw on their first turn (the odds page's rule); a deck with no Basic Pokémon has no odds.
  Speed-ups for the setup, both exact (`key.rs`, "In the setup" and "Irrelevant cards"):
  alike cards from the opening hand on when nothing can go into the deck, and, for a goal
  that reads only the hand on a deck with no card files, every card the goal doesn't name
  alike by kind (Basic Pokémon or not), with dominance pruning in every turn
  (`reach.rs`).
- **Prizes.** Before the player's first full deck search they know none of their prizes, so
  a search starts with a `Prizes` chance (`docs/engine.md`, "Unknown prizes"); the line tree
  shows its branch ("Dragapult ex prized, 13%"). After it the player knew their prizes, and
  the engine assumes cards not filled in as prizes aren't prized.

## Goals

A goal is a combination of parts that must all hold **at the end of the horizon's turn**
(the end of this turn by default; "by your turn N" from a decklist, going first or second),
checked once, when the player would attack or end the turn (owner, 2026-11-30). A card
played on the way doesn't count as in hand: "Rare Candy in hand" means still in hand at the
end; a goal about using it names what it gets into play instead.

| Part | Meaning |
|---|---|
| In hand | At least N (default 1) of a card name or group in the player's hand. |
| In play | At least N (default 1) of a card name or a **group** (as on the odds page: Pokémon, Basic Pokémon, custom groups…) **in play** (default), **Active**, or on the **Bench**. A Pokémon counts by its top card only. "At least 4 Pokémon in play" (Dipplin) is a group count. A **Stadium in play** is a place too. |
| Can attack | Pokémon X is Active, attack Y's cost is payable from its attached Energy, and nothing stops it (Paralyzed, Asleep, "can't attack during your next turn"…), **ignoring only** the going-first turn 1 rule: players know it, and they want to know whether everything else is ready. Lines may include retreating or switching X in. |
| Energy attached | At least N Energy (of given types, or any) attached to a chosen Pokémon in play ("Dragapult ex has Fire + Psychic"). |
| Knock Out | A chosen opponent's Pokémon is Knocked Out (needs the full rules: damage pipeline and KO ladder). |
| Opponent's hand | The opponent has at most N cards in hand at the end of your turn: "disrupt their hand" (Iono, Unfair Stamp, Judge…). |
| Played this turn | The player played a Trainer card of that name (Item, Supporter, Tool, Stadium) or used an Ability of that name this turn, at least N times (default 1). Counts even if its effect found nothing (an Ultra Ball that missed). Pokémon put into play are In play. With `and` it asks questions anchored on a card: "Played Lillie's Determination **and** Basic Fighting Energy in hand", "Played Lillie's Determination **and** used Lunar Cycle **and** Riolu in hand" (the line tree's order answers "before or after"). Owner, 2026-12-02 (M6 22). |

- Built (M6 12): In play counts the top cards of the player's Pokémon (Active, Bench, or
  both) and, for In play, the Stadium in play whoever played it; cards attached to Pokémon
  (Energy, Tools) don't count (Energy attached is their part).
- Built (M6 13): Can attack and Energy attached name the Pokémon by its top card's name, and
  hold if any one Pokémon of that name does. Can attack uses the engine's own attack checks
  (Asleep, Paralyzed, the cost from attached Energy), except the going-first turn 1 rule and
  whether the engine can run the attack's text yet: the goal is whether the player could
  attack. Energy attached of a type counts the units that can pay it (Provides,
  `docs/engine.md`; a Colorless unit counts for no type, M6b 01); **Any** counts every
  Energy card attached.
- Built (M6b 23): Energy attached goals are answered by the one loop ("One model", "Energy
  attached").
- **Same copy** (owner grill, 2026-12-09, #87): within one `and`, after
  its `or`s are spread out, the Can attack and Energy attached parts that name the same
  Pokémon are about one copy of it, which must meet all of them. "Fire Energy on Dragapult ex
  and Psychic Energy on Dragapult ex" doesn't hold with two Dragapult ex holding one each: no
  player asking it means two. Each part is still counted on its own on that copy, so one
  attached Energy may count for several parts: the Energy that pays the attack counts toward
  "at least 2 Energy", and a single unit that counts as every type passes both "1 Fire" and
  "1 Psychic" (whether an attack is paid is the Can attack part's question, which uses the
  engine's cost payment). In play parts stay plain counts: "Riolu in play and Basic Pokémon in
  play" holds with one Riolu, and a Pokémon an In play part counts may be the copy of a Can
  attack part too. Built in the goal check and so the reference search (M6b 30: `spread` and
  `Search::alternative_holds`); the line rules answer the same-name parts folded into one wanted
  Pokémon (#93, "The list").
- `and` / `or` combine parts (as the odds page: `(A or B) and C`). Sets of names ("Dreepy or
  Drakloak") are allowed but rare.
- **Order of work** (owner, 2026-11-30): in hand, in play (with Stadium), can attack, Energy
  attached, played this turn (M6); Knock Out and opponent's hand with the full rules (M8). No "in discard".
- **Later**: prizes taken, damage dealt; goals spanning several turns ("A on turn 1, then B on turn 2"). Don't call those
  "sequences": players use *sequencing* for the order cards are played in.

## Line rules and draw groups (M6a)

Owner grill, 2026-12-03 ([ADR 0004](adr/0004-line-rules-not-exhaustive-search.md)). The
solver doesn't search every legal command. **Line rules** propose the plays toward the goal,
and the engine plays and checks each step. Each chance step splits into **draw groups**,
keyed by what the line rules read, with each group's chance from the closed form. The
positions are the groups, so their number follows the outs, not the deck.

### What the number promises

- **Sound.** A line's odds are exact for that line: every step went through the engine, and
  every group's chance and value hold by a written argument. The number is never above what
  the line really gets.
- **Not complete.** The headline is the best line the line rules found, which can be below
  best play. A better line no rule proposes is a **missed line** ("Missed lines" below).
- So the rules come in two kinds. Rules that **value** a line (draw groups, their chances,
  costs by count) need their exactness argument and tests. Rules that **propose or skip**
  lines (thin before the shuffle, which shuffle-and-draw Supporter, Ultra Ball played or
  kept) need no proof: a wrong one only misses a line.
- **No clairvoyance**, unchanged: a play before a draw can't depend on the draw. After each
  group the line rules choose that group's plays. Prizes stay unknown before the first deck
  search, and deck order unknown after a shuffle.
- Chances are exact, so there is no "About": no estimates, no sampling.

### Scope

M6a answers **In hand, this turn** goals, first with the prizes known (after the player's
first deck search), then before it. Other goal parts and horizons come later, each with line
rules of its own, so nothing in the design is specific to In hand beyond the rules. M6b adds
Can attack and In play ("Can attack goal (M6b)"); from M6b 12 the builder offers In hand, In
play, Can attack and Energy attached, this turn; a goal the line rules don't answer yet, or of
another horizon, shows "Not available yet".

### Outs

The outs as built (M6 22 and 33, `solver/src/solver/outs.rs`; "Outs and goal-aware chance
steps" in the reference part has the details): a card the goal names; a search that can find a
goal card or another out still in the deck; a recovery that can find one in the discard pile;
a draw (an Ability that draws, a Supporter that draws while the turn's Supporter isn't
played). A second copy of an Ability limited by name isn't an out while one in play gives it.
A **requirement** card (what an out not spent needs before it can be used, of a kind or name:
the Basic Fighting Energy Lunar Cycle discards) is an out of its own kind (`OutKind::Requirement`,
M6a 14; there is no separate needed list). Everything else is **harmless** or counted only by
how many (`inert::harmless_effect`). A **sure out** gets a goal card into the hand by itself.

**Outs are ways with requirements** (owner grill, 2026-12-04, [ADR
0005](adr/0005-outs-are-ways-with-requirements.md); decided, to build in M6a before the
review, replacing ticket 13). An out is a way to the goal this turn wherever it is (deck, hand
or in play): a card the goal names, a card or Ability that can bring a goal card or another
out, or a card that meets an out's unmet **requirement** of a kind or name (the Energy Lunar
Cycle discards, Solrock in play for it). "Needed" folds into outs. Requirements by count
(Ultra Ball's two discards, Bench room) are met by any card and make no card an out; the draw
groups count the hand for them, so "Lunar Cycle, then Ultra Ball with room" is still found.
- **Spent**: the out can't be used again this turn: its Ability used or being used (or its
  name's), the turn's Supporter played or being played, no copy left where it could still be
  used (the deck as the player knew it, the hand, the discard pile while an effect of the
  decklist takes it back, being played, an activated Ability in play not yet used, any copy in
  play while the decklist can take a Pokémon out of play), or a Basic to bench with the Bench
  full. Its requirements stop making outs. Every copy in the deck counts as able to reach
  play: wherever tracking is read (a draw's groups, the harmless plays before a shuffle) a draw
  still to come can bring it, so the tighter "only if a draw or search is left" gives the same
  answer. A name in play meets its requirement for the rest of the turn while nothing in the
  decklist can take a Pokémon out of play; otherwise it never counts as met.
- **A requirement of a way has ways of its own** (owner, 2026-12-10, #122, M6b 54, ADR 0005's
  extension; `Rules::requirement_play`): an unmet requirement of a kind or name, of a way not
  spent (an activated Ability in play not used, a card in the hand the player could still use:
  `outs::named_requirements`), is a missing piece: "in the hand" an In hand piece (rule 2's
  search for a requirement card, below), "in play" an In play piece. The In play one is met
  as an In play piece is, by the same rules for every goal: its Basic in the hand benched at
  once, else a search in the hand that finds it played (valued against holding it, as a board
  play that takes away what another part counts, its choice taking that card), then benched;
  drawn, the rules run again and bench it. At every thinning level: it is a play toward a way,
  not a thin. It competes with the goal's own pieces and loses: it is benched only while the
  Bench keeps room for every Pokémon a way to the goal could want there after a draw
  (`Thin::room_for`, the free thins' Bench room), never when the goal names the card (its
  piece's play is the board rules'), never of a Basic whose play isn't known. A way spent, or a
  requirement already met (a Pokémon of that name in play), proposes nothing. **A way that can
  never help** proposes nothing either (owner, 2026-12-10, from #118): a way whose cost takes
  only cards the goal is missing (each discard filter passes no card of the decklist the goal
  isn't short of in the hand) is never used, so no play is made toward its requirements:
  Lucario node 65, one Basic Fighting Energy short, leaves Solrock in the hand for Lunar Cycle
  at "No thinning". Such a way stays an out for the draw groups (a superset only keeps more
  apart). Nothing here is specific to Abilities, Basics or the Bench; the reader is the DSL
  word (a condition on a name in play), so a Trainer with such a condition gets the same.
- **Which outs** (built, M6a 15, `outs::required`): for tracking, a card of the decklist is an
  out wherever its copies are, its searches finding any card of the decklist that is a goal
  card or an out. That is a superset of the outs at the position, fixed for the turn: whether a
  search finds something in the deck can come back with a shuffle of the hand, so it isn't
  read here. An out that can't help only keeps more apart, never less (the same as for the
  outs list, "Outs and goal-aware chance steps").
- **Why spent is exact**: each way an out becomes spent is a fact of the turn so far that no
  later play undoes: an Ability used stays used, a Supporter played stays played, a Pokémon in
  play only gives more names, copies only leave the places they could be used from (a card
  shuffled back into the deck comes from the hand, or from play, which counts while the
  decklist can take a Pokémon out of play), the Bench only fills, and a name in play stays
  there while nothing can take it out. So the outs not spent only shrink as the turn goes on,
  and a card once harmless stays harmless. So a later draw counts the earlier draws' harmless
  cards all together ("One model", "Exactness"), and `SolveError::NotExact` still checks it at
  every draw; the coupling argument of
  thin before the shuffle (`thin.rs`) needs its card harmless for the rest of the turn, which
  this gives.
- **Covered**: the hand already meets a requirement for every use left (each unspent
  Ability that requires it, counted once per name limit). It can be undone by a shuffle of the
  hand, so it changes only which lines are proposed (rule 5's thin, M6a 12), never what the
  draw groups keep apart.
- **The draw groups keep apart** the goal's cards, the outs not spent, and what legality and
  knowledge read (Bench room, Ultra Ball's room, prints seen going back into the deck). The
  harmless test and the groups read the outs from the position, not from the decklist (built,
  M6a 15): a discard filter or an in-play read tracks a card only while an out not spent
  requires it.
- **Rule 2**: a missing goal card first; otherwise each search that finds a different kind of
  out (a search, a draw Supporter, a card meeting a requirement of an out not spent) is an
  option, valued. A requirement card for an out that can't be used without it is searched
  first; for one usable once but not for every use left, the draw first and the search first
  are both options; for a covered requirement the search is at most a thin. Sure outs are
  unchanged.
- **The page's outs list**: cards in the deck and the hand, and Abilities in play not spent
  ("Lunar Cycle (Lunatone)"); spent outs are left off, covered ones stay; no "for what".
  Built (M6a 17, `outs::listed_outs`): each `Out` has its `place` (deck, hand, play) and an
  Ability in play its `ability` name, the Pokémon's top card as its print; the rules still
  read only the deck's (`outs_at`). In the hand: a card that is an out wherever it is and that
  the player could still use (a Supporter only while the turn's isn't played, no Pokémon
  whose Ability one in play gives, no Basic with the Bench full), a goal card (owner,
  2026-12-04), and a requirement card while an out not spent (in the deck, the hand or play)
  requires it. A requirement card in the deck only an out in the hand requires is listed too.
  The page shows them as one list, each card named once (owner, 2026-12-04); the feedback's
  `outs` keeps where each is ("Ultra Ball (in your hand)", "Lunar Cycle (Lunatone)"). Node 44, "Solrock and Riolu in hand": Lunar Cycle (Lunatone) in play,
  Ultra Ball and Meowth ex in the hand; node 50, after Lunar Cycle: none in play, and the Energy
  in the hand no longer listed.
- **Generic by DSL word**: requirements are read from the card files' scripts by the words
  they use (a condition on a name in play, a cost with a filter, a cost by count, a once-a-turn
  limit), never by card name: Lunar Cycle's live in Lunatone's card file. A new requirement
  adds a DSL word (the `card-file` skill) and its reader once; every later card that uses it
  needs nothing more.
- In hand goals only for now; other goal kinds add their requirements with their line rules
  (Can attack: pieces and ways, "Can attack goal (M6b)").

A card with a card file whose effect no line rule classifies (a new effect kind, the test
kit's Unclassified Item) is never played by the solver, and the answer lists it under **Not
considered**, next to the outs. Unsupported cards are listed as before.

### The line rules (In hand, this turn)

Generic by what effects do, never by a card's name; a card-specific rule only for an effect no
other card shares. From any node of the turn (M7 starts the solver after a play too):

1. **The goal already holds**: end the turn.
2. **Search for what's missing.** A search in the hand, or a Pokémon with a searching Ability
   to bench, finds a missing goal card when it can. When several could, a fixed preference,
   not an option: no cost before a cost (Ultra Ball last), then the narrowest filter, so the
   broader searches stay for the other cards. When no goal card is reachable, it finds the
   best out it can: a draw Supporter (by "more draws dominate"), a Pokémon whose Ability draws
   or searches, another search. Meowth ex is "a search that finds an out (Lillie's)".
3. **Before a shuffle-and-draw Supporter**:
   - make every **free thin** first (rule 2 of the draw rules, "Thin before the shuffle", in
     the reference part, with its coupling argument and the Bench room condition). One rule
     for every goal, read from the ways left (#118, M6b 51; owner, 2026-12-10: "The goal
     defines what is needed, and so you know these are not needed"): a play of a card from
     the hand is a free thin when no way left loses anything by it: the card is not one a way
     left wants (not a piece, not required by an out not spent, read from the outs, not from
     the card; a Basic an out requires only by its name in play is benched while the Bench
     keeps room, since that can only help the out, but a card an out requires as a cost, a
     discard, stays in the hand: owner, 2026-12-10; one whose way can help is already benched
     as a requirement at every level, "Outs", so this thin only benches one for a way that
     can never help, Solrock at Lucario node 65); what it spends (the turn's attachment, a Bench spot) is something no way left
     needs, or enough stays for every way that does; and what it changes is read by no way
     left. Bench room counts the ways after the draw: a spot is needed for a wanted Pokémon
     not in play that no Pokémon in play can evolve into, a Basic with a drawing Ability, and
     a Basic an out requires in play other than the one benched (`Rules::spots_wanted`,
     `Thin::room_left`). The rules run again after each thin, so an out the bench turns on
     (Lunar Cycle once Solrock is in play) is then offered as usual. A goal in
     the hand is the simple case (its ways read no board): an Item, a Basic, an Energy attached
     anywhere. With pieces on the board the Energy is attached onto the Active only while no
     way reads the attachment. A **Tool or Stadium** with a card file is the same rule for
     every goal, judged by what it does (#127, M6b 56; owner, 2026-12-10, "Generalize,
     always"): a free thin unless, applied by the engine on this board, it lowers what a way
     left can do (`Rules::thin_costs`, the same engine check the board ways use to turn an
     effect off, read the other way): a Pokémon of the player leaves play; a play the engine
     allowed is refused after it (but another Tool or Stadium, the retreat and the attacks,
     read below); a wanted Pokémon in play newly stopped or short of more Energy; the Retreat
     Cost raised while a way moves X into the Active Spot. A card not in play yet that a way
     uses (a card that can be X of a Can attack way, a Pokémon that is an out) is read from the
     card file (`thin::lowers_for`): an attack cost raised or a play blocked whose target it
     passes. Every alternative's ways count: the draw chooses the alternative again. Nighttime
     Mine with no Tera Pokémon a way could use is free; with one it is not. Festival Grounds
     (a cure) and an HP change (not applied until M8) are free. A Tool also needs every Tool a
     way left reads (named by the goal, tracked by the ways, required by an out) to keep a slot
     among the Pokémon in play after it. A Stadium is held back only when the goal wants a
     Stadium in play, or another Stadium of the decklist is a way (`PiecesTracked::stadium_ways`:
     the goal's Stadium, one that may turn off what stops X, one that may replace a Stadium in
     play that lowers what a way can do, or one an out not spent requires), never because one
     "could help" once drawn; a Stadium that is a way itself is never spent on a thin. Replacing
     a Stadium in play is judged the same way: free when no way reads it (its effect leaving
     lowers nothing, and it isn't the goal's), costly when one does, never when it leaves no way.
     **Recovery** is read from the outs, not the decklist (#127, superseding #56): a thin is
     refused (costly) only when a recovery out not spent (a card in the hand or the deck that
     takes a card from the discard pile into the hand, usable this turn) could take back a card
     a way wants that the thin puts in the discard pile: the Item played, the Stadium replaced,
     or, when the Retreat Cost falls, the Energy on the Active a retreat would have discarded
     (`Rules::recovered_for_a_way`). A free thin is always made, with no
     option. A **costly thin** (#121, M6b 53) is the same play of a card no way left wants
     that takes or worsens something a way could use (the last Bench spot, a Tool slot, a Tool
     or Stadium that lowers what a way can do, the turn's Stadium play another Stadium way
     wants, or the Stadium in play a way reads), ways being left after it: an option valued both ways, made or kept for the shuffle, the
     better kept, as the last Bench spot between two alternatives already is (owner,
     2026-12-10: "merely hurting a way doesn't sound like it should cause the attachment to
     not be considered at all"). Kept, every copy of its print in the hand goes back with the
     hand. A play after which the goal has no way left (a way of the line's alternative dead,
     its Stadium piece dead, or its wanted Pokémon competing, as `board_play` ends the line;
     `Rules::no_way_after`) is never made: for a goal in the hand there is always one, since
     a thin spends nothing the goal names. Free thins come first, then each costly thin in
     turn, then rule 3's searches. The turn's attachment is never a costly thin: its uses
     are the board rules' options ("Board plays before a shuffle"). A thin only adds a line
     or is dropped, so the odds stay exact for the lines proposed. A **Stadium way in the hand
     with another Stadium way in the deck** (#127): the board rules' play of the one in hand
     (turning an effect off) is valued against keeping the turn's Stadium play for the one a
     shuffle-and-draw Supporter in the hand may bring (`Rules::stadium_play_kept_for_another`,
     an option beside holding it); the Stadium kept is a way, so it is no thin and goes back
     with the hand. The draw groups keep a Tool the line may thin apart up to the Tool room only
     when its card file only helps or is read by none (and no recovery in the decklist could
     take back an Energy a way reads, for one that lowers a Retreat Cost); any other Tool and
     every supported Stadium are tracked, for every goal, never counted with the rest. Only of a supported card (#119; owner, 2026-12-10: "better that it doesn't
     thin when we don't know what it does, and the user will see the stadium is unsupported so
     it makes sense to them"). Supported is the status the player sees (`cards::status`): a
     card file, or all the card does read from `cards.json` (a vanilla Basic such as Makuhita,
     a Basic Energy), or a Basic whose only unsupported parts are attacks (owner, 2026-12-10, #118:
     benching it does nothing an attack could change this turn; Solrock still shows as
     unsupported). Any other unsupported Item, Tool or Basic goes back into the deck with the hand; the line only goes away, so the odds stay exact for the
     lines proposed and never rise, and the draw groups count such a card with the rest
     (`Playable`: a kind is kept apart only for a line that plays it);
   - offer each search in the hand **played first or kept**. Played, it and its cost leave
     the deck and it stops being a sure out there; what it finds goes back into the deck with
     the hand, unless it can be played harmlessly first (Ultra Ball → the second Lunatone,
     benched: one more card thinned). Kept, it goes back as one more sure out among more
     cards. Both are valued exactly by their draw groups and the better kept: decided by
     the numbers, never a shortcut formula (a later draw such as Lunar Cycle depends on what
     the first draw left). Played first, the search takes no card a way needs (what it
     takes goes back with the hand unless it is played harmlessly), so it is a **thinning
     search**: offered only at "All thinning", kept below it (owner, 2026-12-10; "The
     thinning option"). A search that takes a card a way needs is rule 2's, at every level;
   - offer each drawing Ability usable now (rule 5's, by effect) **used now or kept** for
     after the Supporter's draw (M6a 11). Used now, its draw comes first and in each of its
     groups the rules apply again: the goal holds or the searches reach it and the line
     stops, else the harmless plays, the searches played or kept, then the Supporter. Each is
     valued by its draw groups, the best kept.
4. **Play the draw**, split it into draw groups, and in each group apply the rules again.
5. **A drawing Ability** (Lunar Cycle) when cards are still missing and what it needs is in
   the hand (the Basic Fighting Energy to discard), then its draw groups. By effect (owner,
   2026-12-03; any Ability that draws, owner 2026-12-09): any activated Ability whose script
   draws for its player, with every effect classified, usable now (its conditions met, its
   cost paid from spare cards, which may take the card it needs), and a Basic in the hand with
   one, benched first when it could then use it. A Pokémon an Ability in play requires in play
   (Solrock for Lunar Cycle) is benched before, by "A requirement of a way has ways of its own"
   ("Outs"), so the Ability is then usable here. What the script does besides drawing (Run
   Away Draw shuffling Dudunsparce and its attached cards into the deck) runs in the engine and
   the line goes on from the state it leaves; an Ability that does harm just loses on its
   odds, so the rule doesn't judge it. Its choices (promoting after the Active leaves play) are
   answered by the choice rules, and a line where the game ends (the Active's Run Away Draw
   with an empty Bench) reaches nothing. Each is an option, all valued by their draw groups,
   the best kept. Chained draws go to any depth. Against rule 2's
   next search, by the order rules (owner, 2026-12-04), where each is provable:
   - the search finds every goal card still short, and every card in the deck the draw could
     matter for (a drawing out, a card an out needs): **draw first**, then search for what is
     still short (couple the lines: when the draw would take the card the search took, it
     takes another, and the free search finds anything that card mattered for);
   - another goal card still short has no search, and the search finds one part: **search
     first** (it takes its card either way; the draw then comes from a smaller deck);
   - no search finds a useful card (a goal card still short, an out of another kind, or a
     requirement card the hand doesn't cover): a search that can take some other card out of the deck is played first, a
     **thin** (a smaller deck with the same outs never lowers the draw's odds); its search
     takes a card that is no goal card or out, else a requirement card the hand already
     covers. A requirement card is useful only **while the hand is short of it** (M6a 12):
     an out still in the deck needs it, or the hand holds fewer copies than the uses left this
     turn that need it (each Ability in play not yet used, and each Basic in the hand whose
     drawing Ability rule 5 could bench and use, an Ability limited by name counted once). A
     covered card stays tracked for the draw groups; this only changes which line is proposed.
     What a thin can take is read from the deck's harmless cards, so every chance step before
     it, the draws and the thin's own `Prizes` chance (its search the first look at the
     deck) alike, keeps the **thinnable** classes apart up to what the turn can still use
     (#81, "One model", "Exactness", "Coarser keys").
   Otherwise (the search finds two parts and a third has none, a search for a searching out)
   the search first is one more option, valued.
6. **Costs by count**: a discard takes spare cards, never what the line still needs: a goal
   card the goal still counts (up to its number), a search still needed for another missing
   card (or for an out that searches, when that card has no search of its own), or what an
   out or an Ability still to use this turn needs (owner, 2026-12-03). Discarding a card the
   line never uses changes nothing it does, so its odds stand. Ultra Ball has room when
   n − (goal cards kept) − (searches played) ≥ 2u for its group (n drawn, u Ultra Balls used).
   Since M6b 20 the spare cards go in the discard choice's order, and a needed card with a
   way back pays the last discard ("One model", "Discards by count").
7. **Each shuffle-and-draw Supporter is an option** (owner, 2026-12-03; was "more draws
   dominate"): each one in the hand, and each a search can pick (Meowth ex), is played and
   valued by its own draw groups; the best is the answer, the one that draws more first among
   equals. For an In hand goal the larger draw always wins (extra cards never lower an "at
   least" goal, and the passive opponent's hand is never read), but Judge's line still reaches
   the line tree with its odds: its shuffle of the opponent's hand counts for goals that read
   it later.

**Searches sharing a deck** (M6a 20; owner, 2026-12-07). A card whose effect searches the deck
more than once (Hilda's Evolution Pokémon and Energy, Dawn's three stages) finds, for rule 2,
whatever any of its searches finds (its filter is their union). Each part finds at most the
cards left in the deck (`docs/engine.md`, "Unknown prizes"), so when the deck holds fewer cards
than this part's picks plus what the later searches of the same deck could take, **taking
nothing** in this part is one more option (`OptionPlay::TakeNothing`, "Take nothing"), valued
like the others: with 1 card left and that card counting as any unseen card (owner,
2026-11-29), Hilda takes the Evolution or the Energy, whichever does better for the goal.
By what the effect does, never by card name (`Rules::deck_short`). Since M6b 26 this is one case
of the getting rule "Taking nothing" ("One model"), which also offers taking nothing when
nothing a search can find is needed or usable this turn.

Built (M6a 03, `solver/src/solver/rules.rs`): rules 1, 2 and 6 with the prizes known, as one
line with no chance step (with the deck known and no draw, a search finds its card for sure,
so the odds are 0% or 100%). Rule 2 takes the goal's parts (its `or`s spread out, the first
alternative that reaches kept), the part with the fewest searches able to find it first, and
plays the preferred search for it (an Item or Supporter, a Basic whose Ability searches when
benched, a Pokémon in play whose Ability searches); that search takes its part's card first.
When no search finds a goal card, a search that finds an out of kind Search (Ultra Ball for
Meowth ex). A search takes, for each missing part, as many copies as the part is short. Rule 6
is checked for the part the search is played for; a search whose discards don't fit in spare
cards isn't played.
A card with an unclassified effect is never played. Every step goes through
`rules::play_step`: a refusal is `SolveError::Refused` with the card and the step, and the
line is a **skipped line** (M6a 18, [ADR 0007](adr/0007-refused-line-skipped.md), "Skipped
lines" below). Before the
first deck search the answer was `Attempt::BeforeFirstSearch` until M6a 09 (below). Tests:
`solver/src/solver/tests/line_rules.rs` (equal to the reference search on no-draw boards;
never above any kept small board's odds).

Built (M6a 04, `rules.rs`): rules 3, 4 and 7 with the prizes known. At a decision with a
shuffle-and-draw Supporter to play, the searches' line (rule 2 alone) is taken when it reaches
the goal; otherwise every harmless play first (`Thin::harmless_play`), then each search Item
in the hand, by the fixed preference, played first or kept, both lines valued and the better
kept (equal: kept), then each shuffle-and-draw Supporter in the hand as an option, valued
and the best kept (equal: the one that draws more). A search played first discards
only cards the shuffle can spare (no goal card, out of any kind or shuffle-and-draw
Supporter) and takes a card it can then bench harmlessly, else as few as it may. With no
such Supporter in hand and the turn's Supporter not played, a search that can find one
(Meowth ex) is played, and each Supporter it can take is an option, valued alike. Every
option reaches the tree (M6a 07, below). The draw splits into the M6 34
groups (`sure_outs.rs`: `Draw::groups`, `Draw::example`), and the rules run again on each
group's example hand; a group whose line is worth 0 is summed into the step's no-way part.
A draw the groups don't value ends the line unreached (0, never above). Judge has its card
file (`.each_player()`, `docs/engine.md`). Tests: `line_rules.rs` (closed forms by hand, Ultra
Ball kept beating played in a big deck and the other way in a small one, Lillie's over Draw 4
Supporter and Judge from the hand and when Meowth ex picks, and the kept small boards with a
shuffle-and-draw Supporter after a first search, all equal). Missed: "kit cards", whose best
line plays the Supporter that draws until 6 (no rule for that shape yet).

Built (M6a 05, `rules.rs`): rule 5 by effect, with the prizes known or named-or-in-the-deck.
At a decision after the draw (no shuffle-and-draw Supporter to play, no search for one), when
the searches' line doesn't reach and a part is short: each usable plain-draw Ability in play
(any drawing Ability since M6b 38)
and each Basic in the hand with one that could use it once benched is an option, beside rule
2's next search by the order rules (draw first, search first, a thin, else both valued); each
option is played and valued, the best kept (equal: the first, the search). An Energy in the
hand whose attach trigger is a plain draw onto any Pokémon (Enriching Energy, M6b 06) is one
more such option, attached from the hand ("Attach Enriching Energy", or kept for after the
Supporter); the reference search sees it too: attaching it is never dominated, it is never an
inert card, it never commutes with another command, and it is never a harmless play.
Its cost's discard may take a requirement card (`spare_with_requirements`). Its draw splits into
groups like any draw (`Rules::draw`), so draws chain to any depth. From the first deck search
a Live import's unnamed prizes count as in the deck here too (`known_deck`, as the engine's
draws and searches count them; "before your first deck search" now reads `has_seen_deck`).
The table for the owner (`rules_table`, `solver/src/solver/table.rs`): the line, the options
valued before its first draw with their odds, and the draw's groups (chance, value, an
example hand, the group's line); printed by `print_node_44s_table` in
`solver/tests/solver_line_rules.rs` (ignored by default). Node 44, "Solrock and Riolu in
hand": 88.55%, 30,782 positions, 1.3 s native and in WASM (about 24k positions a second, so
the site's 250,000 cap is about 10 s). Tests: `solver/src/solver/tests/drawing_abilities.rs`
(closed forms by hand; Draw 4 Supporter then Lunar Cycle, a Lunatone drawn and benched, and a
chain of three draws, each equal to the reference search; the test-only Draw 2 Pokémon) and
`solver_line_rules.rs` (node 44's line). Missed: a drawing Ability used before the
Supporter's shuffle (out of scope for 05): with Draw 4 Supporter and a Basic Fighting Energy
in hand, the reference uses Lunar Cycle first, 76.5% to the rules' 73.2%. Fixed by M6a 11
(below).

Built (M6b 38, `rules.rs`, `rules/way_facts.rs`): rule 5 and the board rules try every
drawing Ability (`rules::draws_for_player`), not only a plain draw; the Enriching Energy test
stays a plain draw (`rules::plain_draw`). Found by a player's report (Alakazam node 170:
Run Away Draw legal, 0% with no line; now 63.64%). What rule 5's arguments assume of the
script, checked for effects after the draw:
- the order rules against rule 2's search: draw first holds when the effects after the draw
  take cards only from play (Run Away Draw): the search after the draw still finds every goal
  card short, the cards shuffled back only add to what it can find, and the coupling still
  pairs the draw's groups with the search's picks. An effect after the draw that took cards
  from the hand could make search first better; that would only miss a line (the odds of the
  line played are exact), and no card does that yet;
- the thin: it comes before the draw and its card is in the hand, so the cards shuffled back
  after the draw don't touch it;
- `pays` and `paying_for_a_draw`: the cost is paid before the draw, from the hand, so what
  follows the draw doesn't change it;
- the draw groups: the effect after the draw is the same in every group, and a later draw
  that would count the shuffled-back cards apart is caught by the exactness check
  (`NotExact`), never valued wrong; a draw with effects still to run is never cut short by
  "the goal holds whatever is drawn".
With the trace on, a legal use of an Ability that draws for its player that rule 5 or the
board rules leave out is named with why (`rule 5 leaves out <print>'s Ability`: an effect no
line rule classifies, a cost not payable from spare cards, one per print, or benched from the
hand and still not usable). Tests: `solver/src/solver/tests/run_away_draw.rs` (Dudunsparce
Benched, and Active with a Bench to promote from: the closed form and the reference search;
Active with an empty Bench beside Draw 4 Supporter: the Supporter's line wins and Run Away
Draw's is 0, equal to the reference search), `tests/trace.rs`, and the report in
`solver/tests/report.rs`. No kept node's odds went down; the 7 that went up are all
alakazam-gengar node 143 (Boss's Orders, Morty's Conviction, and their pairs with each other,
Kadabra and Lillie's Clefairy ex: 0 to 30-60%), each by using Run Away Draw; the positions
baseline records them.

Built (M6a 07, `line.rs`, `rules.rs`, `table.rs`): every option a rule valued reaches the
line tree as `LineStep::Options`, each with what it plays (`OptionPlay`: play, bench, use an
Ability, take with the search being answered, keep for the shuffle), its card, its odds and
its line, the best first (equal: the one the rules chose before, kept before played): rule 3's
played or kept, rule 5's orders, rule 7's Supporters from the hand or from a search's pick. A
draw group's branch carries its name by its outs (`GroupCards`, `Draw::name`; owner,
2026-12-04): the goal cards drawn (each part at most what it is short), the searches by the
goal parts they find (at most the cards short), the other outs by name, and a card an out
needs as drawn or not; a thinnable class the draw kept apart, drawn, after the outs
(`GroupCards::thinnable`, #81: "No outs, Hariyama drawn" beside "No outs"; the tree shows
entries that differ only by thinnable cards as one, named by their outs, when every entry
with those outs has the same odds, so it names them only where they tell entries apart); other tracked
cards that are no out (and a class of different inert cards the outcomes merge) are left out;
none is "No outs". Its `thinning` counts the cards it drew
that its line plays before the next draw and its name doesn't count (owner, 2026-12-04:
they tell apart groups with the same outs at different odds; "Basic Fighting Energy, 1
thinning card" at the Lucario sample's node 67, where Poké Pad thins before Lunar Cycle;
`Rules::thinning_plays`). The tree then shows groups with the same name, the same thinning
count and the same odds as one entry, and two that differ only by one goal card for
another drawn as often as one too ("Riolu or Solrock", `one_of`;
`Rules::shown_as_one`): its chance is the sum, its odds theirs, its example hand and line its
likeliest group's, `groups` how many it holds; `named` lists the example hand's cards its
name counts and its thinning cards, which the page marks. An option's `steps` counts the plays at the start of its
line made only because it was picked (owner, 2026-12-04): up to the first command another
option's line also plays, where the lines rejoin, or its next decision or draw (play Ultra
Ball: its play, its discard, its search and benching Makuhita, not the Lillie's Determination
the kept line plays too). Valuing is done first, so no number changes.
Options at one step never read alike (#69, `rules::one_or_options`): options with the same
play of the same print (two "Retreat into Mega Lucario ex" for two on the Bench, two "Attach
Basic Fighting Energy" onto two Riolu) collapse into the one with the best odds (equal: the
first). When their odds differed, the kept option's `target` names the Pokémon its play is
onto or from and its place (`OptionTarget`: its top card, Active or Bench 1 to 5), read
"Retreat into Mega Lucario ex (Bench 2)", "Attach Basic Fighting Energy to Riolu (Active)";
equal, it reads plain. One option left is no option: the step is that line's next play.
Node 44's Lillie's draw: 158 groups reaching the goal shown as 6 entries (100%: two searches
40.38%, Riolu or Solrock and a search 29.62%, Riolu and Solrock 3.78%; 70.41%: a search and
the Energy 15.62%, Riolu or Solrock and the Energy 3.47%; 28.14%: the Energy 4.72%), and the
tree from about 3.5 MB to 90 KB. Groups worth 0 stay summed
into the step's no-way part ("No way to the goal" on the page, which ends the line), so a
group named "No outs" can still reach (node 44: Lunar Cycle, 28.14%). The owner's table is read
off the tree: the options at every level before the first draw, a nested one named after its
parent ("Judge: play Ultra Ball"), a discard the engine answers itself (one Basic Fighting
Energy in hand) printed as "the only choice", and each group's name. Node 44's tree: 552
chance steps. Tests: `line_rules.rs` (Ultra Ball played and kept with
their closed forms, Lillie's Determination and Judge with Judge's odds from the reference
search, a draw's groups named with their closed-form chances), `drawing_abilities.rs` (two
Abilities' orders, both closed forms), `solver_line_rules.rs` (node 44's options as the owner
reviewed them, every chance step's groups summing to 1 with different names).

**Why a draw group's value is exact** is one argument for every goal now: "One model",
"Exactness" below (M6b 14). It replaced the argument written here with M6a 05; the notes
further down on unknown prizes, the limits before a shuffle and the table of draw values are
its details as they were built.

Built (M6a 09, `sure_outs.rs`, `rules.rs`): **unknown prizes**. Every node of the turn
answers, before the player's first deck search too; the setup horizons (By your turn 1 / 2)
are not answered yet (owner, 2026-12-04: the page marks them "Not available yet" and runs
nothing), so `Attempt::BeforeFirstSearch` is gone. Before the first search the player's
**pool** is the deck and the unknown prizes together (the cards not seen, and those known to
be in the deck); a draw comes from the deck, and the first search opens the `Prizes` chance:
which P of the pool are prized. Both split into groups the same way (`Search::draw_groups`):
- *The key*: every tracked class's exact count, drawn or prized. No group is covered before
  the first search (a search after the draw opens the `Prizes` chance, so it isn't sure). In
  a draw, a print listed in the prize weights (seen going back into the deck,
  `docs/engine.md`, "Exact after seen cards go back in") is tracked, a class of its own
  (classes are off before the first search anyway), so a draw's harmless cards are all prints
  with even weights. In the `Prizes` chance itself (M6a 19) a harmless listed print is
  counted with the harmless cards: only an out or a card the rules read stays tracked.
- *The chance*, as the engine weighs it (`Weighed`): a split of the prizes weighs the product
  of its classes' weights: a listed print's from the knowledge walk, any other class's k of n
  prized C(n, k). The harmless cards' together: in a draw C(their count, k) (Vandermonde:
  their prints' binomials convolve to it); in the `Prizes` chance the coefficient of x^k in
  the product of their weight polynomials, the listed prints' from the knowledge walk and
  C(the rest's count, k). A group's example prizes harmless cards from the first prints in
  counts their weights allow (never a split of weight 0). A draw's group chance sums over the splits, each with the ways
  to draw its counts from the deck the split leaves, over C(D, n); a `Prizes` group's is its
  split's weight. Both are a coefficient of x^P in a product of polynomials, one per class.
  With even weights this is the multivariate hypergeometric over the pool: the deck is the
  pool less a random set of P prizes, so a draw from it is a draw from the pool.
- *The name* of a `Prizes` group: each goal part's copies it leaves in the deck, up to what
  the part is short ("Riolu"); the page reads "If your deck still has Riolu".
- *Why its value is exact.* The argument ("One model", "Exactness"), with the view reading the
  pool for the deck and the prize weights too. Two hands of a draw group differ only by which harmless cards
  they drew, all of even weight: the listed prints' weights after the draw are the same (a
  draw reweighs them by the listed prints drawn, the same counts), and the harmless cards left
  weigh C(their count, k) whichever they are. So every later chance, a draw or the `Prizes`
  chance, has the same groups with the same chances, and the induction holds. The members of a
  `Prizes` group differ only by which harmless cards are prized: after it the deck is known,
  with the same count of every tracked class and of harmless cards, the same view, and
  nothing reads the prize weights again, so a harmless listed print's uneven weights only
  weigh the group, not split it. Draws before the first search keep listed prints tracked:
  their hands' later `Prizes` chance depends on which copies they drew. A later
  draw after the first search may merge an earlier draw's harmless cards with a tracked card
  (inert classes): it is then built without classes, which only splits groups, and a split
  that remains is `SolveError::NotExact`, never a value. The `Prizes` chance comes in the
  middle of the search's effect: each group answers the search's choices for the play as it
  was (the part it was played for, before the shuffle or not), whatever the groups before it
  set.
- *Proposals* (no proof needed): with a shuffle-and-draw Supporter to play, the searches'
  line is one more option when it reaches only sometimes (every copy of the goal card may be
  prized), and taken outright when its odds reach the ceiling (`ceiling.rs`, above every
  line). A group whose ceiling is 0 (its prize-only part, as mid-effect it must be) is worth 0
  and not played out.

Node 26, "At least 2 Riolu and at least 1 Makuhita in hand" (M6a 19): 62.52%, Ultra Ball
first, 155,646 positions (529,052 with Air Balloon and Gravity Mountain, harmless but seen
going back into the deck with Lillie's, each a class of its own in every `Prizes` chance;
that took a split of 6 Prizes from 318 groups to 1,271). Tests: `unknown_prizes.rs` (a
blank Item and Psychic Energy seen going back: the closed form by Bayes, 8 groups to 34),
`solver/tests/report.rs` (the node-26 fixture within the page's cap).

Node 26 of the Lucario sample, "Riolu in hand" (the reference never finished it): Fighting
Gong, 1 − C(U − 3, 3) / C(U, 6) = 99.91% with U = 52 unseen, the ceiling and so best play;
4,809 positions, 0.08 s native. Tests: `solver/src/solver/tests/unknown_prizes.rs` (closed
forms, the reference search with even and with uneven weights, the `Prizes` step's name),
`solver_line_rules.rs` (node 26), and every kept small board, never above. Missed line:
"Lunar Cycle after Fighting Gong", "Hariyama" (66.1% vs 75.4%): Fighting Gong first takes a
second Basic Fighting Energy out of the deck, then Lunar Cycle discards the one in hand; rule
5's thin skipped a search whose filter passes a needed card, even one the hand already holds.
Fixed in M6a 12 (below).

Built (M6a 11, `rules.rs`, `sure_outs.rs`, `key.rs`): **a drawing effect before the
Supporter's shuffle**. At a decision with a shuffle-and-draw Supporter to play
(`before_the_shuffle`), each drawing Ability usable now is an option before anything else:
used now (`OptionPlay::UseAbility`) or all kept for after the Supporter's draw
(`OptionPlay::KeepAbility`, "Use Lunar Cycle after the Supporter"), each valued by its draw
groups, the best kept (equal: kept). In each group of the Ability's draw the rules apply
again, so a group whose searches reach the goal plays no harmless card. A Switch drawn
before the shuffle is played onto the first Benched Pokémon allowed (harmless either way).
- *Groups before a shuffle count playable cards by their limits* (`Playable`,
  `Search::playable_before_a_shuffle`): while a shuffle-and-draw Supporter is still to play
  this turn (in the hand or the pool), the harmless cards split by what can be played before
  it, each class's count capped. As built here the limits left out the cards of the kind in
  hand; since M6b 41 (#104) each is what the rest of the turn could still allow ("One model",
  "Exactness", "Coarser keys"): Basic Energy up to 1 (the turn's attachment unused), Basics up
  to the Bench room, Tools up to the room for a Tool on the Pokémon in play plus the Bench room,
  a Stadium up to 1 (none played this turn; none of the name in play, #54), Items
  uncapped, the rest together. Each limit errs high: splitting more is safe, less is not. A
  card past its limit goes back with the shuffle like any harmless card, so hands of a group
  thin the same number of each class. Outs that no longer help are harmless: a Supporter once
  the turn's is played or being played, and, while a shuffle is still to come, a
  shuffle-and-draw Supporter that draws no more than one in the hand surely does and does
  nothing else (rule 7 plays the larger draw for an In hand goal). Judge stays an out: its
  shuffle of the opponent's hand makes it an option of its own (owner, 2026-12-04).
- *The table of draw values* (`Rules::draws`, `draw_key`): a draw inside a group, not in the
  middle of an effect (no `Prizes` chance, no search's or cost's choices to answer), is
  keyed by the reference search's chance key (`Search::chance_key_merging`: the position, the
  chance, what is left of the action) with the draw's harmless prints one class wherever
  they are (`Keys::merging`), the goal's alternative, and each earlier draw's harmless prints.
  A hit is the stored value, its branch stored without a line (`next: None`); once the best
  line is chosen, each such branch's line is worked out by the rules from its position
  (`Rules::expand`), so every entry of the tree has its line, with the entry's odds. Rule 2's
  line alone is kept by position too (`Rules::searches`): a line worth 0 isn't worked out
  again. Both tables are on with `SpeedUps::transpositions`.
- *Why it stays exact.* The argument ("One model", "Exactness"), with the view reading each
  playable class's count up to its limit. Two hands of a group before a shuffle differ only by which harmless cards
  they drew, with the same count of each playable class up to its limit: the line plays the
  same number of each before the Supporter (a harmless play only moves a card out of the
  hand, so its order against the draw never changes the odds), and the rest go back with the
  hand. The Supporter's deck then differs only in harmless cards, which its groups count
  together, so it has the same groups with the same chances. Two positions with the same
  draw key differ only by where the draw's harmless cards are, so they have the same view and
  the same value: a stored value is the one valuing again would give. The check of 05
  (`SolveError::NotExact`) still runs at every later draw, and a draw whose capped classes
  would merge different cards is built without classes.
- *The `Prizes` chance and the limits* (M6a 24). mlucario-ceruledge node 24 ("2 Solrock"
  and four more In hand goals) was `NotExact`, reported as "counts Hariyama apart": Fighting
  Gong's `Prizes` chance counted every harmless card together, Riolu, Air Balloon, Gravity
  Mountain and the Items with Hariyama and the Supporters, while Lunar Cycle's draw after it,
  with Lillie's Determination still to play, counted the playable ones by their limits.
  Hariyama was only the first harmless card the message named; it is in no group. The
  `Prizes` chance was really inexact there: which playable cards are prized changes how many
  a later draw brings for the line to play before the shuffle. Now, while a shuffle is still
  to come, the `Prizes` chance tracks the playable classes too, each by its exact count (a
  prized card is never drawn, so no limit), and the deck after it has the same count of each
  in every member of a group. In the other order (Lunar Cycle first, the `Prizes` chance
  after), what a later draw must count together is read per group of the earlier draw
  (`Draw::harmless_prints_in`): its harmless cards, and a capped class only where the group
  reached its limit. Below it, every hand of the group has that class's exact count, so a
  later draw may count it apart; at it, the hand holds the limit, so for Energy, Basics and
  Tools (whose limits leave out those in hand) the later draw's limit of that kind is 0 and
  it counts them as harmless again. The Stadium's limit left out those in hand only from
  M6a 26: a harmless Stadium in hand takes the turn's Stadium play as surely as one played,
  so a later draw before the shuffle counted Stadiums apart and raised `NotExact` for
  nothing (`lunar_cycle_and_a_stadium`, Draw 2 Pokémon's draw after Lunar Cycle's, now
  equal to the reference search). One in hand with the name of the Stadium in play can't be
  played and leaves the limit at 1. A later draw still rightly raises `NotExact` when a
  limit rises between the draws: Energy Draw 2 Pokémon benched after Lunar Cycle's draw
  reached the Tools' limit makes room for one more Tool, so hands of that group with more
  Tools would play more (the trace and report tests used that board,
  `lunar_cycle_and_a_tool`, until M6b 41; now `ultra_ball_discards_the_energy`). A `NotExact` names the card the
  later draw counts apart (the one in a tracked class), not the first harmless card that
  differs. Test: `unknown_prizes.rs`, the reference search's odds. **Replaced in M6b 41**
  (#104): the limits no longer leave out the cards in hand, so no play raises one, and a later
  draw counts a kind an earlier group reached together with the rest while the hand holds its
  limit ("One model", "Exactness", "Coarser keys"). The Tools board answers (below the
  reference search, a missed line); a cost that discards a kind at its limit before a later
  draw is the case the check still catches.
- *A draw, a shuffle, then another draw, before the first search* (M6a 25). q-dialogs node 18
  was `NotExact`: Lunar Cycle draws before the first deck search and counts the harmless cards
  together (Boss's Orders, Basic Fighting Energy, Mega Lucario ex for a Solrock goal);
  Lillie's Determination shuffles the hand back, so the drawn cards are seen going back into
  the deck, and its draw tracks those prints (their prize weights aren't even), counting apart
  what Lunar Cycle counted together. Settled against the reference search
  (`unknown_prizes.rs`, the Gong, Lunar Cycle and Lillie's board with 3 Hariyama, "2 Makuhita
  in hand"): Lunar Cycle hands that differ only in which harmless card they drew (Hariyama or
  Psychic Energy, with or without a Switch) have the same odds; so did, by hand, a board with
  more to decide after the Supporter's draw (Draw 2 Pokémon's draw, the Draw 4 Supporter, then
  Fighting Gong and Energy Draw 2 Pokémon, goals 1 to 3 Riolu). Why: at Lunar Cycle's draw
  those prints are not listed (a listed print is tracked there), so their copies are alike to
  the player, and which one
  was drawn changes nothing they know about the prizes; it only decides which harmless print
  is later seen going back. So **the check was too strict, not the groups too coarse**: the
  check now counts a harmless print tracked only as seen going back with the harmless cards
  (`Draw::bucket`, `Class::listed_harmless`), and Lunar Cycle's groups need no more classes.
  Lillie's draw itself still tracks them: inside it, which harmless print went back does change
  the odds (the same board, Lillie's drew Fighting Gong, Makuhita, Switch, Riolu and 4 Psychic
  Energy, or 2 Hariyama and 2 Psychic Energy: the reference gives them different odds, since a
  print seen going back that is drawn tells the player less about the prizes than an unseen
  one). Caveat: this rests on what follows not acting on which harmless print a later draw
  showed; a line that chose differently by what that says about the prizes could tell the
  hands apart. None of the boards above has one. q-dialogs node 18 now passes the check but is
  Too big, within the CI cap and the page's: Lillie's draw of 8 tracks every print that went
  back with the hand (making it fit: #55). Tests: `unknown_prizes.rs` (the reference's odds of the hands alike, the
  board's odds equal to the reference's, Lillie's hands apart).

The Draw 4 board of 05 with the Basic Fighting Energy in hand: 76.50% ("Riolu in hand") and
19.25% ("2 Riolu"), equal to the reference search, Lunar Cycle first. Node 44 of the Lucario
sample with a Basic Fighting Energy for one Boss's Orders (a test-only copy), "Solrock and
Riolu in hand": 92.28%, 137,199 positions, 5.6 s native (1,353,614 positions and 98 s
before the caps and tables); node 44 itself the same 88.55% in 7,442 positions (was 29,486).
Tests: `solver/src/solver/tests/draw_before_shuffle.rs` (the Draw 4 board; closed forms with
Lillie's Determination, the only Fighting Energy in hand: before 49.18%, after 40.78%; many
Fighting Energy left: after wins; a drawn Item, a second Energy, Basics past the Bench room
and a Switch, each equal to the reference search; a group that reaches plays no harmless
card; the same answers with the tables on and off, fewer positions on), `solver_line_rules.rs`
(node 44 with the Energy in hand within the cap, every entry with its line; its table:
`print_node_44s_table_with_the_energy_in_hand`, ignored). Missed line found: with a Basic
Fighting Energy left in the deck, once Lunar Cycle is used the reference attaches one drawn
before the Supporter's shuffle (one card thinned); the rules keep it tracked, since Lunar
Cycle's discard filter reads it all turn (the Lunar Cycle board with Blank Supporters and 3
Fighting Energy in the deck: 76.10% vs 76.48%, "2 Riolu" 16.14% vs 17.20%). A filter whose
effect can't be used again this turn would read nothing: a rule of its own.

Built (M6a 12, `rules.rs`, `outs.rs`, `sure_outs.rs`): **a thin may take a needed card the
hand already holds enough of** (rule 5's thin, above). "Lunar Cycle after Fighting Gong",
"Hariyama": 75.38%, the reference's (Fighting Gong takes the second Energy, or Lunatone when
the deck holds no Energy, then Lunar Cycle draws 3 of 4). That needed the thin's `Prizes`
chance to tell a deck with Lunatone from one without: its groups had merged them as harmless,
though the thin's search reads them (since #81 by the thinnable classes, as draws do). Node 67 of the Lucario sample, "Unfair Stamp in hand":
33.72% → 34.09%, Lillie's groups with an Energy now thinning with Fighting Gong too (1 to 6
cards thinned). Node 44 (88.55%) and node 26 (99.91%) unchanged. Tests:
`solver/src/solver/tests/drawing_abilities.rs` (the kept board; two drawing Abilities that
each discard the Energy, two in hand: a thin, equal to the reference; one in hand, or none on
the kept board: no thin). Missed line found (not on a kept board, so not in the list): no
rule searches for a card a drawing Ability needs (the kept board with no Energy in hand: 0%
vs the reference's 65.42%, Fighting Gong taking the Energy for Lunar Cycle; with two drawing
Abilities and one Energy, the second Energy for the second Ability). Fixed by M6a 16 (below).

Built (M6a 15, `outs.rs` `required`, `thin.rs`, `sure_outs.rs`): **spent outs stop tracking
cards** ("Outs" above: Spent, Which outs, Why spent is exact). The harmless test
(`Thin::unread`, `Thin::harmless_play` and its Bench room) and the draw groups read what the
outs not spent require from the position, no longer the decklist's discard filters and
in-play names; an Ability being used and a Supporter being played count as spent during their
own effects (`Session::ability_in_use`), and a requirement out is tracked only while
`required` says so. The Lunar Cycle board of 11 with Blank Supporters and 3 Basic Fighting
Energy in the deck, "Riolu in hand": 76.10% → the reference's 76.48%, a drawn Energy attached
before the Supporter's shuffle. With Energy Draw 2 Pokémon still in the deck the Energy stays
told apart in Lunar Cycle's draw; a Supporter's filter (the test-only Energy Draw 3 Supporter)
reads nothing once the turn's Supporter is being played. Node 44 (88.55%, 7,442 → 5,460
positions), node 26 (99.91%, 4,809 → 2,781), node 67 (34.09%, 6,007 → 4,851) keep their odds;
node 44 with the Energy in hand rose 92.28% → 92.65% (137,199 → 76,451 positions, 5.9 s → 3.2
s): it attaches a drawn Energy once Lunar Cycle is used, as that board does (the reference is
too slow there to compare). The missed-lines list is unchanged. Tests:
`solver/src/solver/tests/spent_outs.rs`. Missed line found (not on a kept board): **a
requirement card played as a thin before a shuffle of the hand**: the same board, "2 Riolu",
16.14% vs the reference's 17.20% (it attaches the hand's Basic Fighting Energy before the
Draw 4 Supporter, a 14-card deck instead of 15, and uses Lunar Cycle only if the draw brings
another; worked by hand); with Energy Draw 2 Pokémon in the deck, "Riolu in hand", 79.55% vs
81.23%. Rule 3 plays only harmless cards, and a requirement card isn't one: playing it or
shuffling it back is a choice to value. Error found (there before 15): with Psychic Energy in
that deck too, Energy Draw 2 after Lunar Cycle is a second draw before the shuffle, and it
splits the Psychic Energy the first counted as playable (`SolveError::NotExact`).

Built (M6a 16, `rules.rs`): **rule 2 searches for any kind of out**. A missing goal card first
(`Rules::goal_search`, as before); otherwise, for each kind of out still in the deck
(`Rules::wanted_outs`: an out that searches, a recovery, a draw, a requirement card the hand
doesn't cover for every use left, by ticket 12's `hand_covers`), the preferred search that
finds one (`Rules::out_searches`), each an option valued by its own line; a search's choice
that could take several kinds offers each as an option too (`Rules::out_options`). With no
drawing Ability usable (the requirement's out can't be used without it) these are rule 2's
options; with one usable (the hand meets the requirement once, not for every use left) they
join the Abilities as options (rule 5's `Order::Both`); a covered requirement is no option,
at most ticket 12's thin. Rule 2's line alone (`Mode::Searches`, the searches' line) still
looks only for goal cards and outs that search. "Lunar Cycle after Fighting Gong" with no
Energy in the hand, "Hariyama": 0% → the reference's 65.42% (Fighting Gong takes the Energy,
then Lunar Cycle). Node 67, "Unfair Stamp": 34.09% → 35.66% (6,010 positions, was 4,851):
Lillie's groups with Fighting Gong and no Energy now take the Energy for Lunar Cycle. Nodes 44
(88.55%), 44 with the Energy in hand (92.65%) and 26 (99.91%) unchanged, same positions; the
missed-lines list is unchanged. Tests: `drawing_abilities.rs` (that board; two drawing
Abilities and one Energy, Fighting Gong first and an Ability first both options, equal to the
reference; Ultra Ball for Meowth ex and Fighting Gong for the Energy both options, the better
first, equal to the reference).

Where a rule offers options (Ultra Ball played or kept, benching what it found or not), each
option is valued and all of them reach the line tree with their odds; the best is the answer.
The order between plays a rule proposes is fixed by the rules, not tried both ways, except
rule 5's (a drawing Ability or the next search first) and rule 3's (a drawing Ability before
or after the Supporter), both valued.

The owner's line at node 44 of the Lucario sample ("Solrock and Riolu in hand", without Team
Rocket's Petrel, which has no card file), the example throughout: bench Meowth ex and take
Lillie's Determination (rule 2, more draws over Judge); Ultra Ball discarding non-outs, played
or kept (rule 3); play Premium Power Pro and bench Lunatone (harmless plays); Lillie's draws 8
(rule 4); in the groups still short, Lunar Cycle with the Energy in hand (rule 5).

### Draw groups

- **The key is what the line rules read**: each out kind's count (sure searches that find the
  same goal cards are one kind), each needed card, the goal cards drawn, and the rest by
  count; plus what legality reads (Ultra Ball's room, Bench room). Two hands of a group get
  the same proposed line, so a group's value is exact *for the solver* by construction. No
  group ever falls back to its hands, and there is no line reuse.
- **Capped where the rules can't tell more**: for a goal still missing two cards, a third
  sure out changes nothing. A later draw (rule 5) keys by exact counts, since the deck it
  draws from depends on what the first draw took (node 44: Lillie's drew a Riolu, a Solrock,
  one search or nothing useful, each with or without the Energy).
- **The chance** of each group is the multivariate hypergeometric over those counts, from the
  deck as the player knew it.
- **The line of a group** is built from the rules (for a covered group, the count check's
  matching: play those sure outs, take those goal cards, discard spare cards) and played on
  one example hand by the engine, step by step. A group whose example hand or line the engine
  refuses is unreached, worth 0, and its line a skipped line (below); a group with chance 0
  is never played.
- **Unknown prizes** (M6a 09, "Built (M6a 09)" above): before the first deck search, a draw
  and the `Prizes` chance group the same way, by every tracked class's exact count drawn or
  prized, with the engine's split weights (`docs/engine.md`, "Exact after seen cards go back
  in").
- Built for the expectimax and reused (M6 34, `solver/src/solver/sure_outs.rs`): groups from
  count vectors, the closed-form chances, Ultra Ball's cost by count. Recoveries (Night
  Stretcher with a goal card in the discard pile) count as sure outs later.

### Skipped lines

Built (M6a 18, [ADR 0007](adr/0007-refused-line-skipped.md)). When the engine refuses a step
of a line (a command, a choice's answer, a draw group's example hand), the line is dropped
where it meets the decision's other options, the goal's other alternatives or the draw's other
groups (`Rules::not_refused`, `Rules::drop_refused`), and the analysis carries on; a group
left with no line is unreached, worth 0. Sound because the answer is the best line proposed:
dropping one only lowers it, and a better line lost is a missed line. Each skip is recorded on
the answer (`GoalAnswer::Odds::skipped`: the card, the step, the engine's reason,
deduplicated). An engine stop in the middle of a line is skipped the same way. Still errors: every line refused
at the root (the refusal itself), `NotExact` and `TooBig`. A draw group with chance 0 is skipped silently wherever groups are
played. The page shows "1 line couldn't be checked: the odds may be low" under the odds, and
"Report issue" carries the skips (`"skipped"`). `solver/tests/solver_no_refusals.rs` runs the
line rules over every turn node of the imported Live games within 5,000 positions in CI (about
3 minutes) and fails on any skip or error other than Too big, except its `KNOWN` list (each a
case to fix, failing again once it's gone), empty since M6a 25. Its page-cap run
stays by hand. The sweep also found draw groups built in quadratic time (108,646 groups at
alakazam-mkangaskhan node 24, minutes outside the position count): `Draw::groups` indexes them
by key.

### Running it

One Web Worker per goal, with Cancel, and no split across workers. Reaching the **position
cap** reads **"Too big for now"** with the feedback button, and counts as a bug or a missing
rule, never a guess. The seeded, repeatable answer stays: the same inputs give the same answer.

**The cap is a safety limit** (M6b 47; the speed-up session's decision 4, owner 2026-12-10).
With the estimated time left and Cancel the player decides how long to wait; the cap only keeps
a run from taking the tab down, so it is sized by memory, not time (it was 250,000, about 10 s
a goal, until then). A run's memory grows with its positions (the table of draw values, the
stored branches of the line tree): measured on the speed-up session's goals with a counting
allocator (`tests/measure.rs`) and in the WASM itself (`web/scripts/wasm/measure-memory.ts`,
the module's memory after a run), the two agreeing within a fifth, a long run holds 200 to
700 bytes a position (Lucario 23's Riolu and Makuhita: 318 MB at 1,000,000 positions, 1.37 GB
at 4,000,000; the mirror's node 14: 473 MB at 695,415; Lucario 26: 125 MB at 398,961), and a
run with a wide stored tree up to 1,400 (Lucario 23's Riolu at "All thinning": 141 MB at
100,817). So `POSITION_CAP` (`web/src/game/analysis.ts`) is **2,000,000**: about 0.4 to 1.4 GB,
2.8 GB at the worst seen, under the 4 GiB a WASM module can hold. Two guards make running out
of memory read "Too big for now" too, never a crashed worker: the line rules give up as Too
big once the module's memory passes **`MEMORY_CAP`, 2 GiB** (checked at each position,
`solver/memory.rs`; WASM only, so native runs and the tests never see it), and an allocation
that fails anyway is flagged before the WASM stops, so the worker answers Too big
(`tooBigIfOutOfMemory`). A Too big from memory says so in the report (`tooBig.memory`). The
**tests keep their own cap**, 500,000 (`TEST_CAP`, `tests/common/report.rs`, and its copy in
`tests/solver_line_rules.rs`; 250,000, the page's old cap, until M8 06, when registering
Alakazam MEG-56's Psychic Draw took Alakazam games' nodes past it and the owner raised it,
2026-12-11): the positions baseline, the report fixtures and the kept comparisons are
recorded at it, so the page's cap moves neither them nor the test run's time. Recorded again
then (838 entries, 2.29M to 4.64M positions in all): 101 real-node entries moved, all in the
five Alakazam games, where Psychic Draw now finds lines (alakazam-dragapult nodes 73 and 178 and
the mirror's node 65 from 0 to about 0.19 to 0.71; the Alakazam-Lucario game's nodes 70 and
72 "Kadabra and Dudunsparce" up about 0.22, at 387k to 472k positions); "Dunsparce and Flutter
Mane" at those two nodes went from answered to Too big. Lucario 26's report now answers
within the cap (398,966 positions), and Lucario 67's rose from 72,913 to 74,988 positions,
odds unchanged. **Few large tests** (owner,
2026-12-11): a card or a scenario is tested on a small board built for it; only a few large,
realistic nodes are kept, since their positions rise as more cards are supported.

**Too big names the draw** (M6b 42). Each group of a draw played is at least a position, so a
draw whose groups that can happen outnumber the positions the cap has left answers Too big at
once, before any of its groups is played (the reference search does the same with a chance's
outcomes). A Too big answer (`Attempt::TooBig`) carries a solver section whose `tooBig` names
the widest draw the line rules built (`widest`: `card`, whose draw it is; `drawn`, how many
cards it drew or put in the prizes; `groups`, its groups that can happen), `draws` (the draws
whose groups were played; one answered from the table of draw values or too wide isn't) and
`positions` (searched when it gave up). The page shows none of it: "Too big for now" stands
alone (owner, 2026-12-10); `tooBig` is in the Analysis report only. Neither changes an answer within the cap: a goal that answered answers the same.

**Estimated time left** (M6b 43). The solver can't count its positions up front, but it knows
how far through it is. It keeps the **share finished**, 0 to 1 (`solver/progress.rs`): wherever
it tries several things, the part of the run it is in is split evenly among them, and each one
finished is its share done. The places are a draw's groups that can happen, a decision's
options (and the board plays beside holding them, rule 5's Abilities used now or kept, a search
played or kept), and the goal's alternatives at the root and chosen again in a group. Nested
draws and options split their part the same way. At a decision the getting rules work out the
searches' line first and the rest of the decision after it (M6b 44): the searches' line has the
first half of the part when it finished something inside (a draw's groups, options), and the
rest of the decision, with the plays after it, works in the second half; a searches' line that
finished nothing counts for nothing. The share never falls (work after a split
in the same part, such as the plays after a decision played, moves it no further), and it is 1
at the end. Every 1,000 positions, when it has risen, `wasm::line_tree` calls its `on_share`
with it; the worker posts it to the page, which divides the time taken by it for the whole
run's time and shows the time left beside Cancel ("about 20 s left"; `web/src/replay/timeLeft.ts`):
nothing until the share is 5%, then rounded (a few seconds under 10 s, to 5 s under a minute,
to minutes above), counting down between reports. The share is internal: it isn't shown,
isn't in reports, and changes nothing else (the same odds and positions; tests in
`solver/src/solver/tests/share.rs`). Above an hour the estimate is in hours ("about 2 h
left"), and the time so far reads "4m 05s", "1h 02m" (M6b 47). The position cap stays as the safety limit. No progress
bar and no partial odds, live or on cancel. The measuring test (`tests/measure.rs`) prints how
the estimate behaved on the speed-up session's ten goals.

On those goals (cap 1,000,000, all ten at once, native; odds and positions unchanged), the
first estimate shown (at 5%, within about 1.5 s) was of the whole run: Lucario 23 Riolu 5.0 s
for 4.6 s; Lucario 26 14 s for 29.5 s; Lucario 67 23 s for 18 s; Alakazam-Dragapult 37 19 s
for 6.7 s and 15 s for 5.0 s; Alakazam-Mlucario 119 16 s for 5.4 s; Alakazam mirror 14 28 s
for 64 s; Alakazam-Gengar 30 28 s for 23 s. It was within a quarter of the real time from
about two thirds of the run on (4 to 6 s of 5 to 7 s; 14 s of 64 s; 4.3 s of 23 s). Early on it
tends high, since later groups find more draws in the table of draw values. The gap M6b 43
saw (the share reaching 1 at 9 s of Lucario 26's 21 s, "a few seconds left" through the rest)
wasn't `expand`, which takes under 0.3 s on every goal (M6b 44 measured it): the getting rules
work out the searches' line before the rest of a decision, and only the rest split the share.
Since M6b 44 the searches' line has its half (above). On the ten goals at once, before → after,
the share reaching 1 and the run's end: Lucario 26 9.0 s of 21.3 s → 14.0 s of 14.0 s, its
estimate within a quarter from 0.9 s instead of never; Lucario 23 Riolu, whose one big draw is
in the searches' line, is within a quarter only at the end now (first estimate 6.7 s for 3.2 s,
from 5.8 s for 5.4 s); every other goal reached 1 within 0.3 s of its end, before and after.

### Profiling

Built (M6b 44). The solver's Cargo feature `profile` times the parts of the work by name
(`solver/src/profile.rs`: `profile!("part")` at the top of a function times the rest of its
block, less the parts timed inside it; `profile!(all "stretch")` times a stretch whole). Off by
default: without it the macro expands to nothing. The measuring test lists each goal's parts,
the costliest first, with their share of its time and how often each ran:
`MEASURE_CAP=1000000 cargo test --release --features profile --test measure -- --ignored --nocapture`.
The timers add a third to a half to a run's time; compare shares, not seconds.

### Tracing a line

Built (M6a 22). The solver's Cargo feature `trace` prints the line rules' steps to stderr, for
debugging a wrong or failed analysis instead of adding `eprintln!`s by hand. Off by default:
without it the macros (`solver/src/solver/trace.rs`: `trace!`, `trace_at!`, `trace_step!`)
expand to empty blocks, so answers, speed and warnings don't change. Switch it on with
`cargo test --features trace` (with `-- --nocapture` to see a passing test's trace), e.g.
`REPORT=<job.json> cargo test --release --features trace --test report -- --ignored --nocapture`.
It prints, indented by how deep the line is:

- each alternative of the goal tried;
- each draw: the harmless stack (the prints each earlier draw counted together, outermost
  first), its number of groups, the prints it counts as harmless, and which earlier harmless
  card it splits (`splits nothing`, or the card), and when it was built again without classes
  or answered from the table of draw values;
- each group: its name by its outs, its chance, its example hand and its value, and a group
  skipped because its ceiling is 0;
- where `NotExact`, a refusal (a step, a draw's example hand, an engine stop) and a skip are
  raised, each followed by the line so far: the steps played and the groups entered, in order
  (`Lunatone: use its Ability > 's draw: 1 [Basic Fighting Energy] > …`).

Tests read it with `trace::capture` (`solver/src/solver/tests/trace.rs`, run only with the
feature on).

### Missed lines

A **missed line** is **reported** when a player's feedback says so, and **known** once the
owner confirms it or the tests find it. Known ones are listed in
`solver/tests/fixtures/missed-lines.json`: where it came from (a test board or a report), the
board or Study and the goal, the solver's odds, the better line and its odds if known, and its
state (known; fixed by a named line rule; accepted). A known one gets a test board when one
runs under a minute, so the rule that fixes it has a test waiting.

The tests compare the solver with the reference search's kept odds (the small boards' list
and the 812 real-node comparisons, In hand goals): **above** the kept odds is a failure (it
breaks soundness); **below** is a missed line, listed for the owner's review. Both run in
the default `cargo test` (the real nodes in about 1.5 s) and fail when the list is out of
date: a new missed line, changed odds, or one that's gone because a rule now finds the line
(the test board the ticket asks for is the kept comparison itself). `PORYTOOLS_REWRITE=1`
rewrites the list, keeping every report added by hand and the owner's fields (`state`:
`known`, `fixedBy` a rule, or `accepted`; `betterLine`; `note`) of the entries it finds
again. The format is `solver::missed_lines` (`MissedLine`; a report's `source` is
`{"kind": "report", "report": "<its file>"}`, its `referenceOdds` left out when unknown; an
`or` goal of the names has `"or": true`, an `and` leaves it out). Every missed line goes in the
list, `or` goals too: the kept small boards' `or` comparison owns those entries.
Stale games of the wide run (below) are skipped, and their entries kept as they are.

**Feedback** (no backend yet): each goal's answer, and "Too big for now", has **Report issue** (was "Know a better line?", renamed by the owner 2026-12-04). It opens a box ("Please fill in what lines of play are missing, or what looks wrong") and a **Copy** button for
versioned JSON the player sends the owner; a database can store it as-is later:

```json
{
  "format": "porytools-feedback",
  "version": 1,
  "node": 44,
  "turn": "your turn 4",
  "goal": { "...": "the Goal as the Study stores it" },
  "goalText": "Solrock and Riolu in hand, this turn",
  "answer": { "odds": 0.87, "line": ["Bench Meowth ex", "..."] },
  "outs": ["Riolu", "Solrock", "Ultra Ball", "Poké Pad", "Fighting Gong"],
  "notConsidered": ["Team Rocket's Petrel"],
  "skipped": [{ "card": "Ultra Ball", "step": "its discard", "reason": "TooFewPicks" }],
  "solver": { "draws": ["..."], "harmless": [] },
  "cardSupport": "<version>",
  "feedback": "their text",
  "study": "<Study code>"
}
```

A run that fails ("Couldn't find the odds: …") has **Copy error** instead: the same JSON with
`"answer": null`, an `"error"` field after it holding the message, and empty `"feedback"`.

### The report's solver section

Built (M6a 23). Both carry a `"solver"` section with what debugging needs, so a report can be
understood before it's reproduced (`solver/src/solver/report.rs`, `SolverReport`; the format
version stays 1, and older reports simply lack it):

- **An answer's** `draws`: each draw on the answer's line tree, in the tree's order (a draw
  before the draws inside its groups, the options in order), each with `line` (the steps
  from the node to it, in words: "play Ultra Ball", "Lillie's Determination's draw: 1
  Riolu", "keep Lunatone" for an option kept), `card` (whose draw), `kind` (`draw` or
  `prizes`), `harmless` (the prints it counts together as harmless) and `stack` (the harmless
  stack: what each earlier draw it is inside counted as harmless, outermost first), and
  `groups`: every group with a chance, before the tree shows some as one, each with `cards`
  (what makes it a group of its own: the cards it counts apart, by its outs), `chance`,
  `odds`, `example` (the hand its line was played on), `thinning`, and `source`: `line` with
  the `rules` that proposed its plays up to its next draw or the goal's check (`LineRule`:
  `goalHolds`, `goalSearch`, `outSearch`, `searchesLine`, `harmlessPlay`,
  `searchPlayedOrKept`, `abilityNowOrKept`, `supporter`, `searchesOrSupporter`,
  `searchForADraw`, `searchBeforeTheDraw`, `drawingAbility`, `supporterPick`, `outPick`,
  `takeNothing`, `boardPlay` (a board rule's play toward an In play or Active piece),
  `requirement` (a play toward a requirement of a way, #122), `noPlay`; a rule that offered options is listed, each option's line is its
  own), `refused` (the card, step and engine's reason: unreached, ADR 0007) or `ceiling`
  (no line reaches the goal from it).
- **An error's** `harmless`: the harmless stack where the line rules raised it (empty before
  any draw, and for errors raised before the rules run), and for `NotExact`, `notExact`: the
  card the draw counts apart and the draw. `draws` is empty.
- **"Too big for now"'s** `tooBig` (M6b 42, "Running it"): the widest draw the line rules
  built (`widest`: `card`, `drawn`, `groups`), the draws whose groups were played (`draws`),
  and the positions searched (`positions`). `draws` and `harmless` are empty. Report only:
  the page shows no widest-draw line.

A big answer's full section runs to megabytes (Lucario node 26: 74 draws, 15,428 groups,
3.6 MB), too much to paste, so the report carries the first 40 draws and each draw's 20
likeliest groups (`reportedSolver` in `web/src/replay/feedback.ts`), with `groupsLeft` (their
count and chance) on a trimmed draw and `drawsLeft` after the last; `solver/tests/report.rs`
prints the full section of today's run.

The line rules attach each draw's report to its chance step as they build it (never
serialized, never part of a step's equality) and move the chosen tree's into the answer; an
error's stack is kept where each error is raised. The site's call is
`solver::reported_attempt` (`Attempt::Failed` for an error).

A report is reproduced from its Study code (`analysis-report` skill):
`web/scripts/repro/repro.ts` builds the job the page sent for its goal with the page's own
code (`web/src/replay/goalJob.ts`), and `solver/tests/report.rs` runs it natively and prints
the line tree; both print the solver section (`repro.ts` the report's and today's,
`report.rs` today's). Fixed reports stay as regression tests in
`solver/tests/fixtures/reports/`.

## Can attack goal (M6b)

Owner grill, 2026-12-05 (ADR 0005's extension, [ADR 0006](adr/0006-support-relative-to-offered-analyses.md),
rules in `docs/engine.md`). The goal part stays **Can attack** (the UI may word it "Use
attack…"): the Pokémon X is Active, attack Y's cost is paid from its attached Energy, and
nothing stops it, ignoring only the going-first turn 1 rule and whether the engine can run the
attack's text. The goal is checked when the player would attack, so "could declare Y now" and
"uses Y" are the same check. This turn only; Next turn stays shelved.

**What the builder offers** (M6b): In hand, In play (in play, Active or Bench), Energy
attached and Can attack, combined by `and` / `or`. An `and` unites the parts' pieces; an `or`
is spread out as M6a does. **Built (M6b 12):** the builder offers the four and every goal of
this turn runs; a goal the line rules don't answer yet (`SolveError::NotAnsweredYet`) comes back
from the site's call as `Attempt::NotAnsweredYet`, and the page says "Not available yet". A 0%
answer with `noWay` gets the page's one line naming the piece. Tests: "Can attack Mega Lucario
ex and Rare Candy in hand" (the Rare Candy kept) and an `or` of Mega Lucario ex and Riolu
(Mega Brave with no way, Accelerating Stab 100%), in `tests/can_attack.rs`.

### Pieces and ways

The goal turns into **missing pieces**, worked out again at every node:
- **(a) In play**: X in play (or its Basic and evolution cards, or Rare Candy for a Stage 2).
- **(b) Active**: X in the Active Spot.
- **(c) Energy**: the units X is short of for Y's cost, by type (Provides, `docs/engine.md`),
  after cost modifiers.
- **(d) Nothing stops it**: not Asleep or Paralyzed, no lockout on Y, no restriction.

Each piece has **ways**, each with requirements (ADR 0005), read from card files by DSL word,
never by card name:

| Piece | Ways |
|---|---|
| In play | already in play; the evolve chain step by step; Rare Candy (Basic → Stage 2); the In hand searches aimed at the chain's cards |
| Active | already Active; retreat; any "switch your Active with a Benched Pokémon" effect (Switch, Kieran's first mode); the Active leaving play, then a promote |
| Energy | units already attached; the turn's manual attachment; any effect whose script attaches Energy to a Pokémon (Abilities, Trainers) |
| Nothing stops it | evolving X; an effect that removes Special Conditions; Festival Grounds with Energy on X (played, or attaching while it's in play); switching X out and back |

**Turning an effect off** is a way too, offered only when what it turns off blocks a piece or
an out: replacing the Stadium (Nighttime Mine's +{C}), discarding a Tool (Tool Scrapper on
their Genesect, so your ACE SPEC out can be played), switching your Active out of Flutter
Mane's "no Abilities". A lockout on X (Mega Brave used last turn) makes the piece "X moved to
the Bench this turn" (switch or retreat), then the Active piece again.

**Shared limits.** Ways compete for the turn's limits: the one manual attachment, the one
retreat, the Supporter. **Pruning:** a way that a fact of the turn rules out is dropped, the
same kind of fact as spent (no later play undoes it). Lucario on the Bench short one Fighting,
the Active needing one more Energy to retreat, and no acceleration in the decklist: both need
the one attachment, so retreat is dead and the Active piece's only way is a switching card.
The tracked cards are those of the ways left, so the draw groups keep Switch apart and stop
tracking a second Fighting Energy beyond the one needed. Exact by "One model", "Exactness"
(ways are pruned only by facts no later play undoes). When some piece has no way left, the answer is 0% at once, and the page says
which in one line ("No way to get 2 more Energy onto Mega Lucario ex this turn").

### Line rules

**On the one loop (M6b 17, `solver/src/solver/rules/board.rs`).** The getting rules (search for
what's missing, draws, thin, outs with requirements, draw groups keyed by the pieces' cards,
the report's solver section and the table of draw values) run on the pieces unchanged, and
each piece's board rules play its ways; the whole-plan builder of M6b 08 to 11 is gone. A Can
attack part's ways are spread out as the goal's alternatives like an In play part's (M6b 16,
"One model"): how X gets into play (a put: from the hand, or Rare Candy) and into the Active
Spot (stay, a switching card, the retreat), so each draw group chooses again among them.
Which Pokémon is X is a way too: each candidate is valued as its alternative, and the way
picks the copy ("Which copy", built in #90): the stay way's Energy rules take the Active X;
the switch and retreat ways' Energy rules and their switch take the X on the Bench short of
the fewest units (the first of equals), even when another X is Active, and the X moved in once
the Active has been switched this turn; with no X on the Bench, the Active one. X stopped in
the Active Spot is switched out and back only when it is the way's copy.

At each of the player's decisions the board rules come first, in this order:

1. **X into play** (In play): bench, evolve, Rare Candy.
2. **Turn an effect off** (Nothing stops it, and what blocks the other pieces), from the hand:
   a Stadium (it replaces the one in play: another under Nighttime Mine; Festival Grounds,
   alone or with the attachment onto an Asleep or Paralyzed X after it), a card that discards
   Tools taking the opponent's (`discards_tools`: Tool Scrapper on their Genesect, so an ACE
   SPEC way can be played), the attachment onto an Asleep or Paralyzed X with nothing
   attached. Each is played only when the engine shows it turned something off and left no
   piece worse: X no longer stopped, a unit less short, a cheaper retreat while X isn't
   Active, or a play of a way's card (or an Ability that draws, searches or attaches Energy)
   the engine refused before and allows after. So Tool Scrapper is not proposed when the Tool
   blocks nothing, nor another Stadium when the one in play changes nothing X needs.
   **X stopped in the Active Spot** (Asleep, Paralyzed, a lockout on the attack), in the switch
   and retreat ways: moving it to the Bench ends it. Each switching card in the hand to each
   Benched Pokémon, the retreat to each when X keeps the Energy its attack needs, and, for the
   retreat way with no switching card in the hand, the attachment of a Basic Energy card onto
   each Benched Pokémon to pay the retreat back (before a draw finds the switching card): each
   an option, valued. Then the Active piece's way again (the retreat back, or a switching
   card). Evolving X (the In play piece's evolve way) clears a Special Condition by the
   engine's rule.
3. **Accelerate** (Energy): while X is short, an effect usable now that attaches Energy (an
   `attach` fact, a Trainer's or an Ability's) whose target filter passes X; its choices take
   X and an Energy that fills a short unit.
4. **Get X Active**: a switching card (its Benched choice takes X; a "Choose 1" its switching
   mode, by that fact), or the retreat once it is paid.
5. **Attach** (Energy): each Energy card in the hand that fills a unit X is short of, one per
   units and trigger, is an option; so is the attachment onto the Active for its Retreat Cost,
   beside them in the retreat way, and in every way when nothing else uses the attachment (the
   pieces' draw groups count an Energy in the hand as the one it takes). Each drawing Ability
   whose cost only that Energy can pay (Lunar Cycle's discard) is one more option. The one
   attachment is the contested limit ("Board plays before a shuffle"): each use is valued.

A way's needs (`Rules::needs_now`), beside the In play and Active pieces' (M6b 16), add for a
Can attack part: while the attachment is unused and X is short, the Energy cards that pay
the first short symbol (the decklist's Energy cards grouped by the symbol of the attack's cost
they pay, typed symbols first, a group with a card in the hand first); and, for the retreat way
with X stopped in the Active Spot, a switching card. The getting rules find them like any
card a way needs: a search for a switching card or an Energy, a draw.

**Pruning** (the line toward the way ends unreached), facts no later play undoes: the In play
and Active pieces' (M6b 16); the stay way's X locked out of its attack (only moving to the
Bench ends it); X short of more units than the turn can still give it (the attachment used,
or more than one Energy card of the decklist gives), nothing usable in the decklist
accelerating and no Stadium in play that another could replace.

**Draws** are the getting rules' (rules 3 to 5 and 7): each shuffle-and-draw Supporter, each
drawing Ability usable now and each Basic with one benched to use it (Lunatone for Lunar
Cycle), valued by their draw groups. An attach trigger's draw (Enriching Energy) is a draw like
any other, split into its groups (the summed "N others" step is gone). Since the board rules
come first, a play toward a piece (the Energy X needs, a switching card) is made before a
shuffle, never held back through it. The draws are split by M6b 10's classes (below), with
every In hand need's cards counted exactly, every alternative's together.

**Outs and no way** come from the loop's ways (M6b 25, `rules/piece_outs.rs`,
`Rules::piece_answer`; [ADR 0005](adr/0005-outs-are-ways-with-requirements.md)): each way of the
board (its put, its move, the Energy piece) is read at the position, the line not built.
- **Ways by DSL word**, through the effect facts (`facts.rs`, `rules/way_facts.rs`): a switching
  card is a Trainer with `switches_your_active` (Switch, Kieran's switch mode); a search is a
  deck-to-hand search (a Trainer's, a bench trigger's or an Ability's) whose filter passes the
  card it is for; acceleration is an `attach` fact (a Trainer's or an Ability's, not an
  attack's).
- **A card left** is a copy in the deck as the player knows it, or in the hand and not kept
  for an `and`'s In hand part: a kept card serves no way (Dragapult ex with its only Rare Candy
  kept names the In play piece).
- **The In play piece** of a way not met: a card left that can be X, benched (a Basic, not for
  the stay way, while the Bench has room or a card seen can make room: see below), evolving a Pokémon in play that can evolve now and sits where the way wants X,
  or, for the Rare Candy put with a Rare Candy left, onto such a Basic it skips to X. "Can
  evolve now" is the engine's timing rule (`Session::can_evolve_now`).
- **Bench room** (#89): a Basic X can be benched while the Bench has room, or a card of the
  decklist can make room this turn, read by what it does: an effect that takes one of the
  player's Pokémon out of play (`takes_from_play`: Dudunsparce's Run Away Draw from the Bench).
  A Stadium that raises the Bench limit would count too; the engine has none yet
  (`bench_limit`). The no-way claim and the loop's dead-way check read it the same way
  (`Rules::basic_benchable`): a full Bench with nothing to make room names the In play piece.
  With a Basic X in the hand and the Bench full, the board rules play what makes room (a card
  from the hand, or a Benched Pokémon's Ability), each an option, valued; then X is benched.
- **Pruning**: the turn's attachment used, the retreat made, the Supporter played, and whether
  a card of the decklist accelerates. The Energy piece (on X in play, or on the card coming
  into play with what it keeps from the Pokémon it evolves) has no way when X is short of more
  units than one attachment of an Energy card left fills and nothing accelerates, unless a
  Stadium in play could be replaced (one of another name in the deck, or a turning-off play in
  the hand). The switch way's Active piece has no way with no switching card left (a Supporter
  one only while the turn's isn't played); the retreat way's when the retreat is made, or the
  Active needs Energy for it and the attachment can't go there (used, or the Energy piece
  needs it with nothing accelerating, or no Energy card left gives enough units).
- **Nothing stops it**: X stopped in the Active Spot with no turning-off play, switching card
  or free retreat in the hand makes no claim either way; a 0% answer with one is not answered
  yet.
- **Outs** (the page's list) are the cards that meet a requirement of the ways with no piece
  dead: the In play piece's cards (the card that can be X, Rare Candy, the searches that find
  either in the deck), switching cards and the searches that find one, Energy cards that fill
  a short unit (while the attachment is unused) and the searches that find one, the cards that
  accelerate onto X, and a turning-off play's card in the hand. Switching and Energy cards are
  `Named`, searches `Search`. The retreat's Energy is a requirement by count and makes no out.
- **0% at once**: when every way has a piece with no way, the answer's `noWay` names, for the
  goal's first part, the piece of the way that got furthest ("In play", then "Active", then
  "Energy" with the units; a stay way with X in play but not Active names the Active piece),
  and the page says so in one line ("No way to get 2 more Energy onto Mega Lucario ex this
  turn").
- **Discards** a step asks for take cards the line doesn't need (the getting rules' `spare`).

**What the groups keep apart** (M6b 10, `rules/piece_outs.rs`, `Rules::pieces_tracked`, read
from each goal part's ways at the draw, from the decklist, so a superset of what the rules
read for the rest of the turn): an In hand
part's kept cards; the cards that can be X, and Rare Candy when one is an evolution; the
switching cards while X (or another candidate) isn't Active, a Supporter one while the turn's
Supporter isn't played or being played; while the attachment is unused, each Energy card that
fills a unit an X is short of (X in play, or a card that can be X left in the hand or the deck,
with nothing attached), and each giving what the retreat needs when the retreat may take the
attachment; the cards that attach Energy while X is short and the decklist accelerates; and the
searches that find any of these. While an X is stopped or an Ability of the Active is removed,
the switching cards, the Stadiums and every Energy card (exactly: the cure, the retreat back);
while a Stadium is in play, every Stadium; while a Tool is in play, every card that discards
Tools. The outs as before (draws, the requirements of the outs not spent: Lunar Cycle's Basic
Fighting Energy) and every card whose effect moves cards stay tracked. The rest is harmless,
counted together.

**The Energy up to the units needed**: with no acceleration one attachment fills at most one
Energy card's units, so an Energy card that fills is counted up to 1, and not at all when the
hand holds one of its print already; a card past the cap counts with the harmless cards in the
group's key (`Class::way_cap`). While an out not spent requires it (Lunar Cycle's discard), it
is counted exactly instead. The exactness argument is the one argument ("One model",
"Exactness": "Ways" for the facts that prune these ways, "Coarser keys" for the Energy's cap):
the attachment the Energy cap counts on is never held back through a shuffle, since the board
rules make it first.

**Scope left**: one turning-off play from the hand at a time (a search for a Stadium or Tool
Scrapper comes later, and an off card in the deck is no out yet); an Ability unblocked other
than a drawing one isn't played (no card file has an activated searching or attaching
Ability); for the stay way, nothing switches X out and back; a search played or kept before a
shuffle isn't built for pieces; In hand parts in an `and` must hold already.

Tests, each equal to the reference search: `tests/can_attack.rs` (Switch then the attachment;
the retreat paid by the attachment; acceleration keeping the retreat; each candidate for X;
Enriching and Basic Energy each an option; a "Choose 1" switching mode; the `and` with Rare
Candy kept; the `or` of two attackers; 0% naming the Active and Energy pieces);
`tests/draws_on_pieces.rs` (the Draw 4 Supporter after the Energy; a second Energy harmless;
Lunar Cycle discarding the Energy X also needs, and before the Supporter's draw, both options;
Lunatone benched from the hand for Lunar Cycle as the best line; the table of draw values
giving the same odds); `tests/turning_off.rs` (the Stadium replacing
Nighttime Mine; the locked Mega Lucario ex switched out and retreated back, and with a draw for
Switch; Festival Grounds and the attachment curing a Paralyzed X; evolving clears it; Tool
Scrapper before the ACE SPEC switch, and not proposed when the Tool blocks nothing; Flutter
Mane's removed Draw 2 used after Switch); `tests/report.rs` (a Can attack answer's solver
section: its draw's groups, the line rules in each).

**M8 check:** a Knock Out goal is "Can attack + damage at least the HP left"; damage modifiers
(Brave Bangle, Kieran's +30) become more pieces of the same kind, and their card files already
declare them.

**The page** is In hand's: one outs list, the line tree, Not considered; plus the 0% piece
line above.

## One model: goal parts declare pieces (decided, being built)

Owner grill, 2026-12-08 (#66, [ADR 0008](adr/0008-goal-parts-declare-pieces.md)). Today the
In hand rules ("The line rules (In hand, this turn)") and the pieces' rules ("Can attack goal
(M6b)") are two sets; the sections above describe each as built. They become one, and this
section is what the build follows. Words: piece, way, out (`GLOSSARY.md`); "goal card" in the
sections above reads "a card a way needs".

### The model

- **A goal part only declares its pieces.** In hand: the In hand piece (N of a card or group
  in the hand at the end; its way is holding them). In play: the In play piece, and Active for
  the Active Spot. Can attack: In play, Active, Energy, Nothing stops it. Energy attached: the
  Energy piece (on an X in play, put there first by the In play piece's ways when none is). No line rule belongs to a goal part.
- **Getting rules** get the cards the ways left need into the hand: rules 2 to 7 of "The line
  rules (In hand, this turn)", searches sharing a deck, taking nothing, the `Prizes` chance
  before the first deck search, the report's solver section and the table of draw values.
  Written once. They read only which cards the ways left need, and how many.
- **Board rules** use those cards, each for one piece: bench, evolve, Rare Candy (In play);
  retreat, switch (Active); attach, accelerate (Energy); turning an effect off (whatever it
  blocks). The In hand piece has none.
- **One loop**, In hand's: at each of the player's decisions the rules propose the next play
  or options, the engine plays it, and after a draw the rules apply again in each group. The
  whole-plan builder of M6b 08 is gone (M6b 17).
- **Each draw group chooses again** among the goal's `or` alternatives, the candidates for X
  and the ways (retreat or Switch), for In hand goals too: "Riolu or Makuhita in hand" goes
  for whichever the draw made easier. Built for the goal's `or` alternatives (M6b 15, "Order
  of the build"), the In play and Active pieces' ways (M6b 16) and Can attack's (M6b 17).

### `and`

An `and` adds its parts' pieces up; they share the turn's limits. A card can't serve twice:
Rare Candy played to evolve isn't the Rare Candy in hand at the end ("Can attack Mega Lucario
ex and Rare Candy in hand" needs two, or another way into play). Missing In hand cards are
searched for like any card a way needs. A shuffle-and-draw Supporter is offered with In hand
cards in the hand: they go back with it and must be found again, and the odds decide (as rule
3 values a search played or kept). This replaces M6b 09's stopgap (In hand parts already met,
no Supporter offered). **Built in M6b 19** (below).

### Discards by count

One choice for every cost that discards by count (Ultra Ball), in this order:
1. cards no way left reads;
2. copies past what the ways left can use this turn (a second Switch; a second Energy when one
   attachment is all that is left);
3. cards only another alternative's ways need (the retreat's Energy when the line goes for
   Switch);
4. when those run out, a card the line needs that has a **way back** this turn (another copy
   in the deck that a search in the hand finds, or a card that takes it back from the discard
   pile): one fixed pick, the card with the most ways back, never an option per card. An In
   hand piece's cards count the same way.

With no such card, the play isn't proposed. A wrong pick only misses a line. **Built in M6b
20** (below).

### Board plays before a shuffle

Before a shuffle-and-draw Supporter, beside rule 3's harmless plays and searches played or
kept:
- a board play toward a piece that takes no contested limit (a Basic benched with room to
  spare, an evolution, Rare Candy) is made first, always;
- when a limit is contested (the one attachment wanted by X and by the Active's retreat; which
  of two Riolu; Bench room when short), each use is an option, valued;
- keeping the limit unused, its card going back with the hand, is offered only when no use
  toward a piece exists; a spare Basic Energy is then attached as a thin (M6b 10). An Energy X
  needs and could take now is never held through the shuffle (owner, 2026-12-08).
- every other play before the shuffle is rule 3's free thin, the same rule as for a goal in
  the hand, read from the ways left (#118, M6b 51): a harmless Item, the Energy onto the
  Active while no way reads the attachment, and a Basic no way wants, benched while the Bench
  keeps a spot for each wanted Pokémon not in play that no Pokémon in play can evolve into
  (and for the Basics rule 3 counts for every goal); a Basic an out requires only by name in
  play is benched the same way, a card an out requires as a cost is not. One Bench spot left that a way could use
  once cards are drawn keeps the Basic in the hand. A Tool or a Stadium with a card file is
  played while, applied by the engine on this board, it lowers nothing a way left can do and
  every Tool a way reads keeps a slot (Air Balloon before Lillie's; #120, M6b 52), and a
  Stadium while the goal wants none in play and no other Stadium of the decklist is a way
  (#127, M6b 56; rule 3): the same rule as for a goal in the hand, a Stadium in play replaced
  the same way. Any other such play is a costly thin (#121, M6b 53; rule 3): a Basic that
  takes the last spot a way could use, a Tool that takes a slot a Tool a way reads could want
  or that lowers what a way can do, a Stadium that takes the turn's Stadium play another
  Stadium way wants or replaces one a way reads. Each is
  valued made and kept, the better kept, unless the goal has no way left after it: then it is
  never made (with "2 Riolu in play" and two spots, Makuhita stays in the hand). The draw groups keep a Basic apart up to the Bench room, and such a Tool up to the Tool
  room, at the two levels with harmless plays (#104's limits, `Playable`); a Stadium is tracked
  (`board_plays`, and for a goal in the hand too since #127).

### Draws

- Every draw is an option whenever a piece is missing, an attach trigger's too (Enriching
  Energy, attached first to draw for Switch), valued beside the Supporters and Abilities and
  shown with its groups like any draw.
- A draw that comes when the goal already holds (Enriching Energy attached last) isn't shown:
  the line ends at the play, the goal reached. The summed "N others" step goes away.

**Built in M6b 21** (below).

### Taking nothing

A getting rule, written once for every piece (#52; owner, 2026-12-07, `docs/rulings.md`
"Playing a card"): a search for a kind of card ("a Pokémon") may find nothing; a search for
"any card" must take one while the deck has cards. At a search for a kind of card whose
answer takes a card, **taking nothing** (`OptionPlay::TakeNothing`, "Take nothing") is one
more option, valued like the others, when nothing the search can find is needed by the ways
left or usable this turn (a card a way is still short of, an out, a requirement card the hand
doesn't cover), or when the deck is short ("Searches sharing a deck"). It goes by what the
search finds, never by card name.
- **A tie** is taking nothing and taking a card giving the line the same odds of reaching the
  goal by the end of the turn, equal within float noise (1e-12). On a tie taking nothing comes
  first among the options (the player picks what helps later in the game, outside the goal);
  the others stay listed. A goal already at 100% ties every option.
- Taking a card still wins when it helps: a thin before a draw (rule 5's thinning search, a
  Basic benched harmlessly before a shuffle).
- **Before a shuffle-and-draw Supporter**, an Item with no cost that only searches the deck
  for a kind of card (and shuffles it), when nothing it can find is useful and it is no card a
  way needs, is a harmless play: played, it leaves the hand rather than going back into the
  deck with it, and its search takes nothing (or, at "All thinning" only, a card it can then
  play harmlessly, taking nothing one more option; not made at "No thinning", M6b 49).
  Buddy-Buddy Poffin is played benching nothing, keeping the Bench
  room a card from the draw needs. Kept, it would only go back into the deck as a card that
  doesn't help, so it isn't offered kept.

**Built in M6b 26** (below).

### No way, for In hand

A 0% In hand goal names its piece like the others ("No way to get Solrock into your hand this
turn": every copy prized or discarded and nothing takes it back), only when no way is left at
all, never when the line rules found nothing.

**Built in M6b 22** (`rules.rs`, `in_hand_no_way`). "No way left at all" is the part's
ceiling being 0 ("Ceiling stop"): every copy prized (known), in the discard pile or Lost Zone
with nothing in the decklist taking it back, or nothing left that brings one to the hand (read
only at the player's commands). The ceiling is above every line, so the claim is exact; a 0%
with the ceiling above 0 names nothing. An In hand goal names its part (`Piece::InHand`, with
the count: "No way to get 2 Solrock into your hand this turn" past one); an `and` names its
first In hand part with no way when its pieces name none; an `or` names its first part when
every part has none. The line isn't built then, as for the other pieces. Like every piece
with no way, it carries its goal part (`NoWay::part`, M6b 45), so the page names a group part
by the group's name ("No way to get Basics into your hand this turn"). Tests:
`in_hand_no_way.rs` (discarded, prized, two with one left, the part of an `and`, a group part
of an `and`; Night Stretcher in the hand is a way, and a 0% from one search for two Rare Candy
names nothing).
Night Stretcher in the hand taking Solrock back was a missed line (0%, the reference 100%)
until M6b 28 ("Recoveries", below) made the recovery a getting rule.

### Recoveries

A search from the discard pile into the hand (Night Stretcher: `search(Discard, pokemon().or(
basic_energy()), exactly(1), Hand)`) is a getting rule like a deck search into the hand, for
In hand and every piece: the goal search takes a missing card from the discard pile (Solrock
for In hand, a Basic to bench, the Stage 1 to evolve, a Basic Energy to attach), the out
searches a kind of out there. The discard pile is public, so there is no chance step: the
card is there or not, and a recovery with nothing its filter finds isn't proposed.

**Built in M6b 28** (`rules.rs`, `Pools`; `rules/piece_outs.rs`). Each search into the hand
finds in its own pool: the deck as the player knew it, or the discard pile. A recovery never
thins (it takes nothing out of the deck) and isn't played before a shuffle (what it took would
go into the deck with the hand: not built). Its choice's options are cards (the discard pile
is public); the rules read their prints. The pieces read a card in the discard pile that a
recovery in the hand or the deck takes back as a card left for the way, so the piece isn't
named with no way, and the recovery, not the card, is the out (`OutKind::Recovery`, as the
draw groups class it). The discard choice already counts a recovery as a way back (M6b 20).
Recoveries to the deck (Sacred Ash) and attaching from the discard pile (Wondrous Patch) are
not getting rules. Tests: `recovery.rs` (In hand, benching a Basic, evolving into the Stage 1,
attaching a Basic Energy, each equal to the reference; nothing found, not played).
On the 812 real nodes, 21 answers rose, none above the reference's kept odds: Night Stretcher
taking back an Abra, a Kadabra or an Alakazam now reaches the reference's 100% (alakazam-hydrapple
nodes 47, 51, 52; alakazam-mirror 67; alakazam-mlucario 117). Those games are stale, so their
missed-lines entries stay listed until they are rerun.

### Energy attached

An Energy attached part ("at least 2 Fighting Energy on Mega Lucario ex") declares the Energy
piece on X, the Pokémon it names. **Built in M6b 23** (`rules/board.rs`): its ways
are spread like an In play part's, at the place "in play" (a put: from the hand or Rare Candy,
when no X is in play), each with the Energy piece; nothing else is new. The piece asks for
units that count as the type (Provides, `docs/engine.md`; a Colorless unit counts for no type),
or for Any, Energy cards, as the goal checks them (`Cost::Units`, beside an attack's cost,
`Cost::Attack`). Its X is the one in play short of the fewest (the first of equals); its need
is the decklist's Energy cards that may count (`counted_energy`); attach (each Energy card in
the hand that counts, one per units and trigger) and accelerate are Can attack's rules, and so
are the pruning (short of more than the attachment and acceleration can still give, a Stadium
not counted since it changes no count), the outs, the draw groups' classes (the Energy that
fills up to the one card the attachment can use) and the piece with no way ("No way to get 1
more Energy onto Mega Lucario ex this turn"). Nothing stops it and the Active piece aren't its
pieces.

Scope: since #93 Energy attached and Can attack parts on the same Pokémon fold into one wanted
Pokémon ("Fire + Psychic" on one Pokémon is answered); since #94 an `and` may hold several
wanted Pokémon, and since #95 several of them may ask for Energy ("Several board parts in one
`and`", below). Tests, each equal to
the reference search:
`tests/energy_attached.rs` (one attachment short, Any counting a Psychic Energy, an Energy that
doesn't count leaving no way, two short with nothing accelerating, the Energy Attach Item giving
the second, Fighting Gong finding the Energy, the Draw 4 Supporter drawing for it, Any attached
before the Supporter, Makuhita benched first); the page: `Replay.energy-attached-wasm.test.tsx`.

### Several board parts in one `and`: wanted Pokémon (decided, being built)

Owner grill, 2026-12-09 (#87). Today an alternative holds at most one board way, so an `and`
with two board parts is not answered yet. One mechanism answers every `and` of Can attack,
Energy attached and In play parts, whichever parts they are; nothing is written per
combination.

**The list.** An alternative (the goal with its `or`s spread out) is its In hand needs and a
list of **wanted Pokémon** (`GLOSSARY.md`), each with what the goal asks of it: the cards that
can be it (a name or a group), where (in play, Active, Bench), the Energy it must have (an
attack's cost, N units of a type, or several of these), and nothing stopping its attack when
it has one. A part only adds to the list:

| Part | Adds |
|---|---|
| Can attack X with Y | one wanted X: Active, Y's cost, not stopped |
| Energy attached on X | one wanted X: those units |
| In play, N of a group at a place | N wanted Pokémon of the group at that place |

Can attack and Energy attached parts with the same name fold into one wanted Pokémon ("Goals",
"Same copy"): the only place a part's kind matters. Two Can attack parts on one X ask for both
attacks' costs; on two different X the goal is 0% (one Active Spot), by the Active piece having
no way. Each wanted Pokémon has its pieces (In play, Active, Energy, Nothing stops it), and the
board rules there are (bench, evolve, Rare Candy, switch, retreat, attach, accelerate, turning
an effect off) run for each wanted Pokémon instead of for the one X. The getting rules don't
change: they read the cards the ways left need.

**Built as a list (#92), still of one:** an alternative is `board::Alternative`, its In hand
needs and its `wanted` (`board::Wanted`: X, place, the Energy asked, the put and move its way
takes). An `and` with board parts on two Pokémon still has no alternatives (not answered
yet); same-name parts fold (#93, below). The readers go over the list: the board rules
(`board_play`: any wanted Pokémon dead ends the line, each one's plays together, a play
toward two only once), a way's needs (`needs_now`), the discard choice's order
(`board_ways_name`), the piece with no way and the outs (`piece_answer`: an alternative has a
way when each wanted Pokémon has one, its outs are theirs), what the draw groups keep apart
(`pieces_tracked`), and the In hand needs the draw groups read. The table of draw values'
key holds the alternative's index, the whole list. One reader still takes the first entry:
`board_answer`, which wanted Pokémon a choice of a play serves.

**Built: same-name parts folded (#93, `board::alternatives`, `Wanted::fold`).** Can attack and
Energy attached parts of one `and` that name the same Pokémon fold into one wanted Pokémon: its
`attacks` (each must be usable, each paid on its own from the same attached Energy: two
attacks' costs aren't added) and its `units` (each Energy attached part's). The Energy piece
asks all of them of one copy (`way_facts::Cost`, a list of asks); X must have every attack.
The copy follows the attack's way: the folded wanted Pokémon takes the Can attack part's put
and move, and two Can attack parts fold only where their put and move are the same (the other
combinations are other alternatives). How short a folded X is: with one ask, its units as
before; with several, the fewest Energy cards of the decklist (any number of each print) that
meet every ask once attached (`folded_short`), 0 when they are met. One card lowers that by at
most one, so the pruning, the piece with no way ("No way to get 2 more Energy onto Mega Lucario
ex this turn"), the outs, the draw groups' classes and the attachment's uses (a card fills when
it lowers it) read it unchanged; a goal with one ask reads exactly what it read before.
Answered now: "Fire Energy on X and Psychic Energy on X", "Can attack with X and at least N
Energy on X", two attacks on one X; parts on two Pokémon since #94 (below). Tests
(`tests/folded_parts.rs`), each equal to the reference search: two types one attachment short with the Energy Attach Item; two types with
nothing accelerating (0%, the Energy piece 2 short); Mega Brave and at least 3 Energy (Switch,
then the third; 0% when the retreat needs the attachment); Aura Jab and Mega Brave on one Mega
Lucario ex; Corkscrew Punch and Confront on a Makuhita benched this turn; a Psychic and at
least 2 Energy found by the Draw 4 Supporter (the Fighting Energy no out). The page:
`Replay.energy-attached-wasm.test.tsx`.

**Shared limits**, the rule of "Board plays before a shuffle", over every wanted Pokémon's
pieces together:
- a play toward any piece that takes no contested limit is made at once;
- a contested limit makes each use an option, valued: the one attachment (X's Energy, Y's
  Energy, the Active's retreat), Bench room when short, what an accelerator attaches to, the
  turn's Stadium play;
- pruning counts the wanted Pokémon together: X short 1 and Y short 1, one attachment, nothing
  accelerating, is 0% at once though each alone has a way. Still a fact no later play undoes.

**A play that takes away what another part counts** (evolving the Riolu that "Riolu in play"
counts, or the one holding the Energy an Energy attached part counts) is a contested play: an
option, valued beside the others, never made at once and never banned. "Riolu in play and Mega
Lucario ex in play" with one Riolu in play and Mega Lucario ex and a second Riolu in the hand
evolves the old Riolu (one benched this turn can't evolve) and benches the new one. Pieces are
worked out again at every node, so a part that stops holding gets its ways back. A way's need
for X can therefore come back after X was in play: "Exactness" ("What is tracked only shrinks",
rewritten in #94) rests on the cards a way may need being tracked from the decklist all turn,
not on a need ending.

**Which copy** is a wanted Pokémon, when several in play could be: the way decides. The stay
way takes the Active copy; the switch and retreat ways take the Benched copy short of the
fewest units, even when another copy is Active; each draw group chooses again among the ways,
so the odds pick the copy. Active X short 2, Benched X short 1 and Switch in the hand: attach
to the Benched X, then Switch (owner, 2026-12-09). **Built for a single Can attack part (#90,
`Rules::target_x`):** until the Active is switched this turn the switch and retreat ways take
the Benched copy (the Active one when no X is on the Bench), after it the X moved in; the stay
way takes the Active copy. The line plays the switch first and attaches to the copy it moved
in (the board rules' order: get X Active, then attach), the same copy and odds as attaching
to it on the Bench first. An Energy attached part alone keeps "short of the fewest"; folded
with a Can attack part it follows the attack's copy.

**How the choices multiply.** Each wanted Pokémon's put (from the hand, or Rare Candy) and the
Active one's move (stay, switch, retreat) are spread as alternatives, so they multiply: "2
Dreepy in play and Can attack with Dragapult ex" is up to 2 × 2 × 2 × 3 = 24. Only the certain
cuts are made: Rare Candy only for a Stage 2, no combination needing more Rare Candy or
switching cards than the decklist holds, a move only for the one wanted Pokémon that must be
Active. A goal with several wanted Pokémon may be Too big until the speed-up session (#60);
the odds stay exact and the positions baseline shows the cost (owner, 2026-12-09).

**No way.** When one piece has no way by itself the line is as today. When the pieces only fail
together, the page names the ones that compete: "No way to get all of these this turn: 1 more
Energy onto Mega Lucario ex, 1 more Energy onto Riolu."

**A piece is named as the goal names its part (M6b 45, owner 2026-12-10).** Each named piece
carries its goal part (`NoWay::part`: the part's index in the goal's order, `and`s and `or`s
flattened depth first, `Goal::part_count`; a folded wanted Pokémon keeps its first part's). The
page words an In play or In hand piece with the goal's own words for that part: a group by its
name, the place where the part wants it ("No way to get 3 Basic Pokémon onto the Bench this
turn", "into play", "into the Active Spot"), never as a list of the group's cards. A part that
names one card reads by the card's name, as before. The same for each piece of a "No way to
get all of these" list. The solver's group is only names and prints, so the words stay the
page's.

**Built (#96, `Rules::competing`, `piece_answer`).** The answer's `noWay` is one list (owner,
2026-12-10): empty for no claim, one piece with no way by itself, or the several pieces that
compete, in the goal's order, each worded on the page as its own line is today ("1 more
Energy onto Riolu", "Solrock into play", "Makuhita into the Active Spot"). Pieces that compete
keep their outs (owner, 2026-12-10): each alone still has its way, and the page lists the cards
it would use beside the line, so the player sees the solver knows them. An alternative whose wanted Pokémon each have a way is dead
together when they compete for one of two limits, each a fact no later play undoes:
- **the attachment** (`short_together`, below): each Pokémon short of Energy names its Energy
  piece with the units it is short; the Active short for a retreat way names that way's Active
  piece;
- **Bench places** (`bench_together`): more wanted Pokémon than free places that can only get
  into play by benching a Basic X (not in play, nothing in play they can evolve from now, not a
  Bench part's X in the Active Spot), and no card of the decklist makes room. Each names its In
  play piece. Wanted Pokémon one Basic of the decklist could be both are left out, since the
  goal may count one Pokémon for both. The board rules end a line there too.

When every alternative is dead, a part with no way in any alternative by itself is named as
before; else the first alternative dead together names its competing pieces; with no
alternative dead together the naming is unchanged. An alternative dead together keeps its outs
(above); one with a piece that has no way by itself gives none.
A 0% the rules merely find names nothing. Tests: `several_energy.rs` (each short 1 with
nothing accelerating, naming both Energy pieces; the retreat and Solrock, naming Makuhita's
Active piece and Solrock's Energy; the Energy Attach Item in the deck and nothing drawing it,
0% naming nothing), `several_wanted.rs` (two Basics and one place, naming both In play pieces;
two that must be Active, the Active piece alone), `folded_parts.rs` (one piece alone, as
before). The page: `Replay.goal-parts.test.tsx`.

**Outs** stay one flat list, every wanted Pokémon's together: a search or a draw serves
several parts, so sections per Pokémon would repeat them.

**A Stadium in play** (an In play part naming a Stadium) is a piece of its own, not a wanted
Pokémon, and its own ticket: its way is playing the Stadium card, found by the getting rules
like any card a way needs. It counts whoever played it, as the goal check does. A Stadium the
goal wants is never replaced by a turning-off play, and playing it takes the turn's Stadium
play, contested with a turning-off Stadium like any limit.

**Built: several wanted Pokémon, at most one asking for Energy (#94).** `way_facts::covers`
answers an `and` of In hand, In play (of 1; of any number since #97), Can attack and Energy attached parts and `or`s of
them when its parts ask for Energy at most once (one part, or same-name parts folding into one
wanted Pokémon); `board::alternatives` keeps the list whole and gives up (not answered yet) only
when an alternative holds two wanted Pokémon asking for Energy. The board rules run for each
wanted Pokémon (`board_play`):
- **at once**: a wanted Pokémon's one play, when it takes no contested limit and nothing another
  part counts, is made at once, the first in the goal's order;
- **Bench room when short** (`bench_contested`): fewer places than the wanted Pokémon not in
  play that a Basic of the decklist could be, benched: every play is an option, valued;
- **takes away** (`takes_away`): the play is followed to the next command, its choices answered
  as the board rules answer them, and it takes away when a wanted Pokémon met before (X where
  the way wants it, Active when it must be, its Energy) isn't after. Then every play is an
  option and so is **holding** them: the getting rules' decision without the board plays
  (`Rules::or_hold`), its own options listed beside the plays. At the next decision the board
  rules apply again, so the held play is offered again. With nothing for the getting rules to
  do, holding isn't an option and the play is the line. Whether a Pokémon can evolve now is the
  engine's (`Session::can_evolve_now`, the legal commands), never a rule of its own;
- **the Active Spot** (`one_active_spot`): of two wanted Pokémon that must be Active, a later
  one that a card of the decklist can be together with the first takes the first's move; one
  that no card can be together with it has no way to the Active Spot (`Move::None`), so the
  alternative is dead and the answer 0% names the Active piece;
- a choice of a play serves the wanted Pokémon it is for (`board_answer`): a switch the one
  that must be Active and isn't, Rare Candy the one it puts into play, an effect attaching
  Energy the one asking for Energy (since #95, an option per wanted Pokémon short, below);
- an "on the Bench" part whose X is the Active has a way (a switch moves it out): no piece
  with no way is claimed, and the line goes on (found while building: before, a lone "X on the
  Bench" with X Active claimed no way).

The draw groups track the Active piece's switching cards and retreat Energy whether X is
Active or not when the goal has several wanted Pokémon (`pieces_tracked`): a play toward one
can take another out of the Active Spot. Pruning together (built in #95, below) and "No way to
get all of these" (#96, "No way" above) came later: with the Bench short every use is an option
and each line ends when a wanted Pokémon is dead, so the odds are exact.

Tests (`tests/several_wanted.rs`), each equal to the reference search, with the positions the
rules visited: two Basics, two Bench places (benched at once; 3); one place (0%, each alone
100%; 0 since #96, the pieces named at once); one place and Dudunsparce (each bench an option, then Run Away Draw makes room; 17);
"Riolu in play and Mega Lucario ex in play", the old Riolu evolving and the new one benched
(6); the same with the Draw 4 Supporter after the evolve, looking for the Riolu the evolve took
away (30 and 42, with 1 and 2 Riolu in the deck); Can attack with Mega Lucario ex and Solrock
on the Bench found by Poké Pad (20); Mega Lucario ex Active and Riolu on the Bench by one Switch (8) or the retreat (6); two
wanted Pokémon that must both be Active (0%, the Active piece with no way; 0). None was Too
big. The page: `Replay.can-attack-wasm.test.tsx` (Can attack and Riolu on the Bench).

**Built: several wanted Pokémon asking for Energy (#95).** `way_facts::covers` answers an `and`
of In hand, In play (of 1; of any number since #97), Can attack and Energy attached parts and `or`s of them, whichever
ask for Energy; `board::alternatives` no longer gives up. What is new for the Energy pieces:
- **the attachment** is contested when the board plays put it onto two Pokémon (each wanted
  Pokémon short of Energy, and the Active for the retreat a Can attack part's retreat way
  takes): each use is an option, valued, never made at once (`board_play`). A use onto one
  Pokémon only is made at once, as before;
- **an accelerator**: its play is made at once (it takes no limit), and its choices are options
  (`Rules::accelerator_options`): the Pokémon it attaches to, each wanted Pokémon short whose X
  the choice offers, and the Energy it takes, for each the first card that fills a unit of it
  (one per print). With one, `board_answer` takes the wanted Pokémon short whose X the choice
  offers (the first asking for Energy else);
- **pruning together** (`short_together`): with the attachment unused, nothing in the decklist
  accelerating and no Stadium in play under a Can attack part, two Pokémon short (a wanted
  Pokémon in play short of its Energy, or the Active short of its Retreat Cost for a retreat
  way) leave no way: one attachment fills one Pokémon. It's 0% at once, though each part alone
  has a way. The pieces that compete are named (#96, "No way" above). Each
  shortage only falls by an attachment, so it is a fact no later play undoes; a wanted Pokémon
  not in play yet isn't counted (its shortage isn't known), and its line ends when it is put
  into play short.
- **a play that takes away** the Energy another part counts (evolving the Riolu holding the
  Fighting that "at least 1 Fighting on Riolu" counts) is an option beside holding it, as #94
  built (`takes_away` reads the Energy piece as met or not).

What the draw groups keep apart is each wanted Pokémon's Energy together (`pieces_tracked`, each
goal part once): every Energy card that fills a unit any of them is short of, and the retreat's.
The Energy's cap is unchanged: with nothing accelerating the turn attaches one Energy card,
whichever Pokémon takes it, so one copy of each print that fills any of them is all a line can
use ("Exactness", "Coarser keys").

Tests (`tests/several_energy.rs`), each equal to the reference search, with the positions the
rules visited: X and Y each short 1, a Fighting in the hand and the Energy Attach Item in the
deck (the attachment onto the Active, which the Item can't reach, then the Draw 4 Supporter
draws for the Item; 21); the same with nothing accelerating (0% at once, each alone 100%; 1);
the Item's Energy onto either of two Benched Pokémon, an option (6); Can attack with Makuhita
needing the retreat's Energy and Solrock short 1 (0% at once, 2; Switch in the hand, 6; the
Draw 4 Supporter for Switch, the attachment onto Solrock, 21); two Energy cards and the Draw 4
Supporter (54), and the Energy in the deck (119); the Riolu holding the Energy and Mega Lucario ex
in play, or Energy on Mega Lucario ex (8 each). None was Too big.

**Built: In play counts above 1 (#97).** `way_facts::covers` answers an In play part of any
number, alone, in an `or` and in an `and`. `board::alternatives` makes an In play part of N into
N wanted Pokémon of its group at its place (`Wanted::count`, `Wanted::copy`), each with its put
spread like any wanted Pokémon's (so they multiply: 2 Dreepy with Rare Candy in the decklist is
4 alternatives). What is new:
- **a Pokémon of its own**: copy k is met by the (k+1)th Pokémon of the group where the part
  wants it, the Active first, then the Bench in order (`Rules::x_placed`). So the copies are met
  exactly when the part's count is, as the goal check counts it. Different parts may still count
  one Pokémon ("Same copy": In play parts stay plain counts);
- **the Pokémon in play that count are met; the rest are put into play** by the In play piece's
  ways, the board rules running for each copy as for any wanted Pokémon. The copies not met
  need one card of the group each: their needs are one need of as many (`needs_now`), so the
  getting rules look for 2 Riolu, not 1 twice; Rare Candy likewise for Rare Candy puts;
- **evolving one that counts** takes it away when the evolution isn't in the group: the copy it
  met isn't after, so it is an option beside holding it (`takes_away`, as #94 built);
- **more than the place holds** (Active 1, the Bench its limit, in play both): the copies past it
  are dead at once and their part is the piece with no way, named with how many are missing
  ("No way to get 6 Riolu into play this turn", below);
- **too few Bench places** (`bench_together`): the copies of one part each need a place of their
  own (`Wanted::copies`), unlike two parts one Basic could be both. When the copies of one part
  are all that compete, that part is the piece with no way, with its number, not a "No way to
  get all of these" list of one. An Active X leaves a copy out of the count only for an "on the
  Bench" part (a switch can move it there).

The piece with no way names an In play part by its cards, "Riolu or Solrock" as an In hand
part's (before, the first card's name: a group named one of its cards); the page words it by the
goal's part since M6b 45 ("No way" above). Per alternative, a part has a way by itself only when
every copy has one.

**How many are missing (M6b 45, owner 2026-12-10).** A named In play piece of a part of more than
1 says how many are missing, as the Energy piece does: `Piece::InPlay`'s `count` is the part's
number less the Pokémon in play that count for it, with `more` when some do ("No way to get 2
more Dreepy into play this turn" for 3 Dreepy with one in play). It is a fact of the board
(`Rules::counted`: top cards at the part's place, as the goal check counts), never how many
could still be reached. Two parts may count one Pokémon, as the goal check counts each part on
its own ("Same copy": In play parts stay plain counts), so "2 Riolu in play and 7 Basic Pokémon
in play" with a Riolu among 5 Basics in play names 2 more Basic Pokémon, not 3. With none in
play the count is the part's number with no "more" ("No way to get 2 Riolu into play this
turn"); a part of 1 reads as before.

Tests (`tests/in_play_counts.rs`), each equal to the reference search, with the positions the
rules visited: 2 Riolu with one on the Bench and one behind Poké Pad (5), on the Bench too (5),
both in the hand (3); 2 Riolu with the Draw 4 Supporter, 1 or 2 in the deck (7, 9) and none in
play with 3 in the deck (14); 3 Basic Pokémon in play, a Riolu in the hand and Solrock behind
Poké Pad (6), on the Bench (0%, 10), with the Draw 4 Supporter (10); 2 Riolu and Can attack with
Mega Lucario ex, Poké Pad (18) or the Draw 4 Supporter (28) finding the Riolu; 2 Riolu and Mega
Lucario ex in play, evolving one of two Riolu and benching a third (6; 0% with no third, 5); 6 on
the Bench and 7 in play (0% at once, the In play piece named with its number; 0); 2 Riolu with
one Bench place (0% at once, named the same; 0). None was Too big. The page:
`Replay.in-play-count-wasm.test.tsx`. M6b 45 added: 3 Riolu with one in play and one Bench
place (2 more), none in play (3); a group part on the Bench, the second of an `and`; two parts
counting one Riolu (2 more, not 3). The page: `Replay.goal-parts.test.tsx`.

Found while building, not changed: the getting rules don't evolve as a thin before a shuffle.
With Makuhita Active and Hariyama in the hand, the reference search evolves Makuhita before the
Draw 4 Supporter (one card fewer shuffled back) and the line rules don't (a missed line, for a
count of 1 too).

**Built: a Stadium in play (#98).** An In play part whose cards are all Stadiums, of 1, in
play, is the Stadium piece (`Alternative::stadium`), alone, in an `or` and in an `and`; one of
more, on the Active Spot or Bench, or mixing Stadiums and Pokémon stays not answered yet, as do
two Stadium parts of different cards in one `and`. What is new:
- **met** when a Stadium of the group is in play, whoever played it (`Rules::stadium_met`, as
  the goal check counts). The opponent's copy counts, and the reference search's ceiling now
  counts it too (before, its speed-ups gave 0% where the plain search didn't);
- **its need** is a card of the group in the hand while none is in play (`needs_now`), found by
  the getting rules like any card a way needs; its cards and the searches that find them are
  tracked exactly by the draw groups;
- **its play** is made at once (it takes the turn's Stadium play, which no other board play
  wants, below);
- **no turning-off Stadium** is ever played for a wanted Pokémon of an alternative with a
  Stadium piece (`Rules::stadium_part`): with the goal's Stadium in play it would replace it,
  and with it not in play yet it would take the turn's Stadium play, leaving the piece with no
  way. A line that plays one is always 0%, so leaving it out is a certain cut rather than an
  option valued (the ticket's "each use an option" gives the same odds). With the goal's
  Stadium in play, no other Stadium may lower a cost (`keeps_stadium`), so the Energy piece is
  pruned as with no Stadium in play; with it not played yet, it may (it can replace the one in
  play);
- **no way** (`stadium_answer`, `stadium_dead`): none in play and the turn's Stadium play made,
  or no copy left that can come to the hand (the In hand part's ceiling of 0: every copy prized,
  or discarded with nothing taking it back). It is named as an In play piece: "No way to get
  Festival Grounds into play this turn".

Tests (`tests/stadium_in_play.rs`), each equal to the reference search, with the positions the
rules visited: Festival Grounds in the hand (2), behind the Card Search Item (5), behind the
Draw 4 Supporter with 1 or 2 in the deck (7, 9); the only copy discarded (0%, named; 0); a
Stadium played this turn (0%, named; 0); their Festival Grounds in play (already true; with
Riolu in play behind the Draw 4 Supporter, 9); Festival Grounds and Can attack under Nighttime
Mine (the goal's Stadium replaces the Mine; 4); Nighttime Mine wanted and Festival Grounds in the
hand (0%, the Energy piece named; 0); Heavy Test Stadium wanted behind the Draw 4 Supporter with
Festival Grounds in the hand (the draw, never Festival Grounds; 50). None was Too big. The page:
`Replay.stadium-wasm.test.tsx`.

**Order of the build**, each on small boards equal to the reference search: which copy the
ways take; the same copy in the goal check and the reference search; the list of wanted
Pokémon with same-name parts folded (every goal answered today keeps its odds and positions);
several wanted Pokémon (shared limits, pruning together, the 0% line, plays that take away what
another part counts, the Exactness recheck); In play counts above 1; a Stadium in play. Next
turn stays shelved.

### Exactness

One argument for every draw group, whatever the goal (M6b 14; **for the owner to check**). It
replaces "Why a draw group's value is exact for the line" (M6a 05) and M6b 10's extension to
ways. The notes further up on unknown prizes (M6a 09, 19, 25), the limits before a shuffle
(M6a 11, 24, 26) and the Energy's cap (M6b 10) are its details as they were built; each is
named below where it enters.

**What is claimed.** A line is something the player could really follow: its plays before a
chance step are fixed before it, and after it the line goes on by what the player then holds
(no clairvoyance). The solver doesn't play the line on every hand a draw can give. It splits
the draw into **draw groups**, plays the line on one **example hand** of each, and gives the
step the odds

> Σ over the groups of (the group's chance × the odds of the line from its example hand).

The claim is that this sum is exactly the chance the line reaches the goal. Two things make it
so:

1. **The chances are right**: each outcome of the draw is in exactly one group, and a group's
   chance is the sum of its outcomes' chances.
2. **A group's hands are worth the same**: from every hand of a group the same line can be
   played as from the example hand, card for card but for one harmless card standing in for
   another, with the same chances at every later chance step.

What needs no argument: anything that only **proposes**. An option (Ultra Ball played or kept,
which Supporter, a search or a drawing Ability first), the fixed preference between searches,
which cards a discard takes, which alternative of an `or` the line goes for: each proposed
line is valued exactly by its own groups, and the answer is the best of them. A line's exact
odds are never above best play, so a bad proposal only misses a line. A skipped line
(ADR 0007) only lowers the answer, and a group whose ceiling is 0 really is worth 0.

**Tracked and the rest** (M6b 39, the speed-up session's decision 1; **for the owner to
check**). At a chance step every print of the pool (the deck; before the player's first deck
search, the deck and the unknown prizes together) is **tracked** or in **the rest**
(`GLOSSARY.md`). Tracked, each class counted on its own:

- *the cards the ways left need*, of every alternative of the goal, every candidate and every
  way together (`pieces::Needs`; for the In hand piece, the cards it wants in the hand; for
  the board's pieces, the cards a way may need this turn, `Rules::pieces_tracked`, below);
- *the outs not spent*: a search, a draw, a recovery, and a requirement card while an out not
  spent requires it (`outs::required`);
- *a card a line rule can play or read this turn*, beside those (`sure_outs::rule_plays`,
  `Rules::board_plays`): every card usable this turn whose effect searches the deck (rule 2's
  searches, rule 3's played or kept, rule 5's thin, a search before a shuffle that finds
  nothing useful, a search into play), whatever it could find now; every recovery into the
  hand; and with pieces on the board, every Stadium and card that discards Tools (turning an
  effect off) and every card that makes Bench room. Read from the card files, never from what
  the deck or the discard pile holds now;
- on top, what thinning keeps apart, unchanged: while a shuffle-and-draw Supporter is still
  to come, the **harmless** cards the line plays before it, by kind, each up to its limit
  (`Playable`: the attachment, Bench room, a Tool per Pokémon, the Stadium; Items with no
  limit); before the first deck search, a print seen going back into the deck (its prize
  weights aren't even); and each **thinnable** class (#81), the cards of the rest a search
  still usable this turn could take out of the deck, counted up to what the turn can still use
  ("Coarser keys").

Everything else is the rest, counted **together**, as one number, whatever a card's own
effect and whatever the decklist. No way left needs a card of the rest, no out not spent
requires it, no line rule plays or reads it, and a discard takes it only as "any card". A card
of the rest is **harmless** when it may also be played as thinning before a shuffle: its play
moves no other card (`inert::harmless_script`), and a Tool or Stadium only when its play
changes nothing here. Only the harmless cards are played by a rule (right before a
shuffle-and-draw Supporter, tracked there by their limit); the rest's other cards are never
played. Until M6b 39 a card whose own use moves a card between zones was tracked whether a
rule played it or not, and a decklist with a card that reads the hand's or the deck's size had
no harmless cards at all (`Thin::new`); now the rules before a shuffle stay off for such a
decklist (a harmless play would change the hand's size), but the counting doesn't depend on it:
the hands of a draw group have the same size. The reference search's draws keep the old rule
(its best play may play any card).

*Why "can play or read" is exact.* Each card a line rule plays is tracked by one reason above:
a card a way needs; an out (draws, the searches and recoveries that find a needed card or an
out); a search or recovery that finds nothing useful (rule 5's thin, the searches played before
a shuffle, the discard's "way back"); a board rule's own plays (`off_plays`, `room_plays`), or
the harmless plays and thins, by their limits and thinnable classes. What a rule reads besides
those is the board, the turn's facts and counts. A card of the rest can't become tracked later
in the turn: what the rules can play is read from the card files and only ends (a Supporter
once the turn's is spent, a once-a-turn Ability used); a needed card is read from the decklist
and one-way facts; and an out is identified from the decklist: a draw is one whenever usable,
and every search and recovery is tracked whatever it finds, so a **recovery** whose discard
pile only later holds a card a way needs (a needed card discarded with a way back, M6b 20) was
already tracked at every earlier draw. A requirement card can still start being required when
a recovery becomes an out after a discard; the check (below) catches that.

Node 44 of the Lucario sample, "Solrock and Riolu in hand", at Lillie's Determination's draw:
Riolu and Solrock (needed), Ultra Ball, Poké Pad, Fighting Gong (searches), the Basic Fighting
Energy (Lunar Cycle requires it) are tracked; Boss's Orders, the Psychic Energy and the other
cards no rule plays are the rest. A group is "1 Riolu, 1 Poké Pad, 1 Basic Fighting Energy and
5 cards of the rest".

**The view.** What the rules can read of a position: each tracked class's count in the hand,
in the pool and in the discard pile, the number of harmless cards in each of the three (never
which ones), the deck's known top and bottom cards (a harmless card there as any harmless
card), the board (the Pokémon in play and what is attached, the Stadium, the Bench room), the
turn's facts (the Supporter, the attachment, the retreat, each Ability used, the Stadium
played) and, before the first deck search, the prize weights of the prints seen going back.

**1. The chances are right.** A group's key is what the draw adds to the view: how many of
each tracked class were drawn (the harmless count is what is left of the draw). Different keys
share no outcome, and every outcome has a key. The chance of a key is the multivariate
hypergeometric: the ways to take those counts from each class's copies, over the ways to draw
that many cards from the pool; it reads only the classes' sizes, and it is the sum over the
hands with those counts because the copies of a class are alike to the player. Before the
first deck search the pool is the deck and the unknown prizes, weighed as the engine weighs
them (M6a 09: with even weights the deck is the pool less a random set of prizes, so a draw
from it is a draw from the pool; with prints seen going back, the split's weights). The
`Prizes` chance groups the same way, by what is prized.

**2. A group's hands are worth the same.** The hands of a group come from one position and
have the same key, so they have the same view: they differ only in *which* harmless cards
they drew. Claim: **two positions of the turn with the same view are worth the same to the
rules**, and the line from one is the line from the other with harmless cards swapped for
harmless cards. By induction on the chance steps the line still has ahead (a line is finite:
the rules build it whole; the cards left in the pool are no measure, since a shuffle puts the
hand back):

- *The rules decide from the view.* The getting rules read which cards the ways left still
  need and how many (the needs against the tracked counts in the hand), the searches and draws
  that can be used (tracked: outs, or a card a rule can play) and what each can find in the
  pool (tracked counts), the requirement cards (tracked while required), the board and the
  turn's facts. Costs by count take spare cards: every card but what the line still needs,
  which is read from tracked counts, so the same number is spare in both, and a card of the
  rest passes every discard filter that takes it (it passes none but "any card", or an out
  not spent would require it). The fixed preference reads the decklist and the search's print,
  never the order of the hand or the deck. The goal's check reads the needed cards in the hand,
  and its ceiling where the needed cards are. A board rule reads its piece's ways: the board,
  the turn's facts and the cards those ways need, all in the view. Where a rule compares
  options it compares their values, equal in both positions by the induction.
- *The engine answers alike.* The rules play tracked cards only (a harmless play before a
  shuffle is tracked by its limit), and whether a play is legal reads the hand's tracked cards,
  enough other cards by count, the board and the turn's facts. A search offers the pool's
  prints its filter passes, and the rules take tracked ones: a card a way needs, an out, or
  before a shuffle a Basic to bench, tracked there by its limit; rule 5's thin takes a card
  of a thinnable class, kept apart while the deck may run short of it ("Coarser keys"). A
  card that takes cards back from the discard pile is the same: the rules take tracked ones.
  A discard is offered every card, and the rules take spare ones by count: where the
  example discards a card of the rest, the other hand discards one of its own; no rule plays
  or reads it afterwards, in the discard pile or anywhere, so which one doesn't matter. So each step of
  the line plays from both positions, and leaves two positions with the same view again.
- *A later chance step is the same step.* Its pool has the same count of every tracked class
  and of harmless cards in both positions, so it has the same groups with the same chances
  (part 1 reads only counts), and each of its groups leads to positions with the same view
  from both, worth the same by the induction. This needs the later step to count **together**
  everything the earlier one did: a card harmless at one draw must be harmless at every later
  one (or sit with all the others in one class). "What is tracked only shrinks" below says why
  it holds, and the check enforces it.

So every hand of a group gets the example's line and the example's odds.

**What is tracked only shrinks.** Each reason a card is tracked can end during the turn and
never comes back:

- *An out is spent* by a fact no later play undoes ("Outs", "Why spent is exact"): an Ability
  used stays used, the Supporter played stays played, a Pokémon in play only gives more names,
  copies only leave the places they could be used from, the Bench only fills, a name in play
  stays there while nothing in the decklist takes a Pokémon out of play. A requirement card is
  tracked only while an out not spent requires it.
- *A way's needs can come back* (#94, **for the owner to check**). With several wanted Pokémon a
  play toward one can take away what another counts (evolving the Riolu that "Riolu in play"
  counts), so a way's need for X, for the switching card that brings X back to the Active
  Spot, or for Rare Candy can open again after it ended. The argument therefore doesn't rest
  on needs ending: the pieces' draw groups (`pieces_tracked`) track what a way **may** need
  this turn, read from the decklist and from facts that only run one way, never from whether
  a need is open now:
  - every print of the decklist that can be a wanted Pokémon, all turn, in play or not;
  - Rare Candy, all turn, when a card that can be X isn't a Basic;
  - for a wanted Pokémon that must be Active, the switching cards and the Energy that pays the
    retreat while X isn't Active, or might stop being so: another copy of X, a card that can be
    X left, or (with several wanted Pokémon) all turn, since a play toward another can take X
    out of the Active Spot;
  - the Energy piece's Energy, for every wanted Pokémon that asks for Energy, together (#95):
    what fills X in play, and what fills a card that can be X left in the hand or the deck
    with nothing attached. Taking an X away (evolving it into
    another name) only ends what its copy in play read; a copy left still reads what it
    always did, and with none left the way is dead.

  What a way is ruled out by stays a fact no later play undoes (M6b 10, 16, 17 as built): the
  attachment used stays used, the retreat made stays made, the Supporter played stays played,
  a card that attaches Energy or switches only leaves the places it could be used from, the
  Bench only fills (no card of the decklist making room), a Pokémon put into play this turn
  can't evolve this turn (the engine's timing rule, `Session::can_evolve_now`: a card that
  lets it evolve would change this fact, and is not in any decklist yet), X's units short only
  fall (nothing in scope removes attached Energy; a Stadium in play that raises a cost is why
  the prune waits), so two Pokémon short together with one attachment and nothing
  accelerating stay so (#95; a play that takes a wanted Pokémon's Energy away only raises
  what it is short of), and a Stay way's X locked out of its attack stays locked while it stays
  Active. A way ruled dead is not undone by another part's play: a dead way ends the line, and
  the alternatives that differ from it are valued on their own. The In hand piece's one way,
  holding the cards, is never pruned: its need is the same all turn.
- *A limit before a shuffle* (M6b 41, #104) is what the rest of the turn could still allow,
  read from facts no play raises: the attachment unused, the Bench room, the room for a Tool
  (on the Pokémon in play, a Tool per Pokémon less the Tools attached, and on each the Bench
  could still take), the Stadium play unused. It never leaves out the cards of the kind the
  hand holds, so discarding one raises nothing. Each play of the kind lowers it by one (the
  attachment, a Basic benched, a Tool attached, the Stadium played); benching a Pokémon moves a
  Tool's room from the Bench to the Pokémon. It ends when the Supporter is played.
- The needs read every alternative, candidate and way **together**, so when a draw group
  chooses again among them (M6b 15) it reads nothing the groups didn't keep apart: which
  alternative a group's line goes for is decided from the view, by comparing the values of
  the lines toward each, equal in two positions with the same view by the induction.

**A needed card that leaves the hand stays tracked.** Tracking goes by print, from the
decklist, wherever the copies are. A card a way needs that is discarded or shuffled back with
the hand is counted apart by the next draw exactly as before, so `and`'s shuffle with In hand
cards in the hand and a discard with a way back change nothing above.

**Coarser keys.** In four places a key holds less than the exact counts, each with its own
reason:

- *Covered groups* (`sure_outs.rs`, "Why a covered group is worth 1"): from a deck the player
  knows, when the sure searches in the hand can be matched to the needed cards still short
  and their costs fit by count, the key caps each count at what the matching can use. Every
  hand of such a group reaches the goal by playing its matched searches, so each is worth 1,
  and the group draws no more. The example's line shows it; the argument for the other hands
  is the matching.
- *Limits before a shuffle* (M6a 11 and 24, M6b 41, `Playable`): a playable class counts up
  to its limit, what the rest of the turn could still allow of its kind (above, "What is
  tracked only shrinks"): Basic Energy 1 while the attachment is unused, Basics the Bench room,
  Tools the room for a Tool on the Pokémon in play plus the Bench room, a Stadium 1 while none
  was played this turn, and 0 for a Stadium of the name in play (it can't be played this turn:
  one of another name would take the turn's Stadium play first, #54), so it counts with the
  rest. The cards of the kind the hand holds are never left out (until #104 they were, and a
  discard or a Pokémon benched between two draws raised a limit: `NotExact`). Hands at the
  limit drew at least as many as the rest of the turn can play of the kind, so they play the
  same number before the Supporter and the rest go back with the hand like any harmless card:
  the Supporter's pool differs only in harmless cards. Every limit errs high (more groups,
  never fewer hands told apart than needed). A later draw must count a class an earlier group
  reached together with the harmless cards (`Draw::harmless_prints_in`), and may count one
  below it apart. It does when the hand holds at least the kind's limit then (`Playable::cap`,
  reading the harmless stack): every hand of the later draw then holds what the rest of the
  turn can play, since no play raises a limit and each play lowers it as it lowers the hand. A
  hand below it (a cost discarded cards of the kind) counts the kind apart, and the check says
  `NotExact`, rightly: another hand of the earlier group kept more of them.
- *A way's cap* (M6b 10, `Class::way_cap`): with one attachment left and nothing that
  accelerates, an Energy card that fills a short unit counts up to 1; copies past the cap are
  read by no way left and count with the harmless cards. With several wanted Pokémon asking
  for Energy (#95, **for the owner to check**) the cap counts what all of them can still use:
  the one attachment goes onto one Pokémon, whichever wanted Pokémon (or the retreat) takes
  it, so a line plays at most one Energy card from the hand this turn, and one copy of each
  print that fills any of them is all it can read. The cap is the same number as before,
  taken over the union of the prints that fill any of them.
- *Thinnable cards, "enough left"* (#81, owner grill 2026-12-09, `sure_outs::Thinners`,
  `Class::enough`). Rule 5's thin plays a search to take a card that helps nothing out of the
  deck, so it reads which harmless cards the deck still holds: a harmless card in the deck is
  **thinnable** while a search still usable this turn could take it out as a thin. Thinnable
  cards that the same searches can take are one class (Hariyama and Makuhita when only Poké
  Pad takes both). At every chance step of the line rules, a draw or the `Prizes` chance, a
  class keeps apart how many of its cards stay in the deck (the pool, before the first deck
  search) only below **enough**: one for each use of its searches still possible (each copy
  in the hand or the pool, a Supporter once while the turn's isn't spent, each Ability in
  play not used, a search ahead in the effect being played), plus the cards the later draws
  could take but the smallest of them (whichever comes last, the thins that matter come
  before it), plus the unknown prizes before the first deck search. With no draw possible
  after the step, nothing is thinnable: a thin then changes nothing a draw reads. At or above
  enough a hand counts the class with the harmless cards; below, exactly. A class where every
  outcome leaves enough is harmless as before. Every count errs high (more groups, never fewer
  hands told apart than needed). A class counted up to a limit too (`Playable`, a way's cap) is
  counted exactly. A print seen going back into the deck keeps a class of its own.

  *Why it's exact.* Two hands of a group that both leave enough of a class differ only in
  harmless cards, as before, and in how many of the class stay in the deck, both at least
  enough. **Once enough, always enough**: from one chance step to the next, the thins played
  take at most one card each and use up one use each, a shuffle of the hand only adds cards
  to the deck, and the draws counted only leave (the next draw takes at most its own count,
  which enough counted unless it is the smallest, and then the next step's enough drops by at
  least as much), so the class leaves enough at every later step of the turn in both hands,
  and every later step counts it with the harmless cards (`Draw::harmless_prints_in`; the
  check holds it). So every thin the line plays finds a card of the class in both hands, and
  the class reads as harmless cards for the rest of the turn. Below enough the count is exact,
  the same in every hand. The sum over a group's hands is then the example's, by the
  induction above. What is tracked still only shrinks: searches and draws only leave the
  places they are counted in, and the check (`NotExact`) stays as it is.

  On the two boards that showed the gap (`drawing_abilities.rs`): the Draw 4 Supporter, then
  Poké Pad taking the one Hariyama before Lunar Cycle, now equals the reference search (80.97%;
  81.23% before); with Fighting Gong and Makuhita too, 74.67% to the reference's 74.69%
  (74.71% before). A draw that kept a class apart names it in its groups as drawn ("No outs,
  Hariyama drawn" beside "No outs").

  Cost, measured on the Analysis reports (owner to judge, #81): lucario-67 ("Unfair Stamp in
  hand") 30,628 positions before, 72,915 now (each thinnable print tracked exactly instead:
  105,795), odds 35.66% → 35.97%; lucario-26 ("2 Riolu and Makuhita") 160,273 before, 398,961
  now (exactly: 519,765), so Too big for the page's 250,000 cap, odds unchanged (62.52%). Most
  of node 26's rise is before the first deck search, where enough adds the 6 unknown prizes.
  Over the whole positions baseline (833 entries): 720 unchanged, 95 with more positions, 2.3
  times the positions in total (1.76M to 4.03M over the entries that answer both ways), and
  three more entries Too big, all at alakazam-dragapult node 37 (Abra and Dudunsparce,
  Kadabra and Abra, Kadabra and Dudunsparce; 95k to 106k positions before). lucario-67's are
  the only kept odds that moved. The cost falls on big decks mid-game; turning thinning off
  there is #60's.

**Unknown prizes** (M6a 09, 19, 25). The view holds the prize weights. Hands of a draw group
differ only in harmless cards of even weight, so the weights after the draw are the same and
every later chance, a draw or the `Prizes` chance, has the same groups with the same chances.
The members of a `Prizes` group differ only by which harmless cards are prized; after it the
deck is known with the same counts, and nothing reads the weights again.

**The table of draw values** (M6a 11, `Rules::draws`). A draw inside a group, not in the
middle of an effect, is stored by a key that holds its view: the position with the draw's
harmless prints as one class wherever they are, the chance, what is left of the action, the
alternative, and each earlier draw's harmless prints. Two positions with the same key have the
same view, so the line the value was worked out for plays from both, with those odds.

**The check.** At every draw the rules look at each earlier draw the line is inside (the
**harmless stack**) and fail with `SolveError::NotExact` if this draw would count apart two
cards an earlier one counted together. So "what is tracked only shrinks" isn't trusted: where
it fails the answer is an error naming the card and the draw, never a number. Known cases:
a cost that discards cards of a kind an earlier draw counted at its limit, before a later draw
(Ultra Ball's discard taking both Psychic Energy after Lunar Cycle's draw reached the
attachment's limit, `harmless_limits.rs`): another hand of that group kept one, so the
later draw rightly counts them apart. Two it caught are gone: a limit that rose between two
draws (a Pokémon benched making room for one more Tool, a held card discarded), since no play
raises a limit from M6b 41; and one it caught wrongly, fixed by counting a harmless print
tracked only as seen going back with the harmless cards (M6a 25).

**What the argument rests on, and the check doesn't cover.** The check compares what draws
count; it can't see a rule reading more than the view. These are held by review and by the
comparisons with the reference search:

- every line rule decides from the view only. A new rule, a board rule above all, is checked
  against "The rules decide from the view" when it is written;
- the facts are right about which cards move cards (`facts.rs`, `inert::harmless_script`): a
  card wrongly called harmless could be played as a thin where it does something;
- "a line rule can play or read it" (`sure_outs::rule_plays`, `Rules::board_plays`) covers
  every card a rule plays: a new rule that plays a kind of card no reason above tracks (a Tool,
  a card that switches for an In hand goal) must add it there, or the rest would hold cards a
  line plays differently. The check sees that only where a later draw counts the card apart;
- a requirement card that starts being required during the turn (a recovery becoming an out
  after its card is discarded, when the recovery has a requirement of its own): the check
  catches it as `NotExact`, never a number;
- the classes the engine's chance merges (alike and inert cards) are worth the same, by their
  own older argument (`key.rs`; `inert.rs`, "Why it's exact");
- a covered group's matching is right (`Draw::covered`). The line rules give a covered group
  its example's line and odds; the check that the sure line reads only the group's counts
  (`Draw::line_reads_counts`) runs in the reference search's use of the groups, not here;
- M6a 25's caveat: a draw before the first deck search counts together harmless prints that a
  later shuffle shows going back, which is right while no line acts on what that says about
  the prizes;
- what the pieces track reads the decklist and one-way facts, not open needs (#94, above): a
  board rule that reads a card the pieces don't track, or tracking that reads whether a need is
  open now, would break it where a play takes away what another part counts. The check sees it
  only where a later draw counts the card apart;
- the harmless-play limits read facts no play raises today: the Bench's size and a Tool per
  Pokémon are fixed (`bench_limit`, `tool_limit`), nothing in a decklist takes a Pokémon out of
  play or a Tool off one during the line, and a Stadium of the name in play stays unplayable.
  A card that changes one would raise a limit between two draws; the check catches that, as a
  later draw then counts the kind apart;
- the thinnable classes' "enough" counts every search into the hand and every draw still
  possible this turn (`sure_outs::Thinners`): one it missed would make enough too low, and the
  check sees that only where a later step counts the class apart again.

The way's caps (`Class::way_cap`) moved over unchanged; the harmless-play limits (`Playable`)
err high from M6b 41 (the speed-up session's decision 3, below).

### The speed-up session (#60; decided, built in M6b 39 to 44)

Owner grill, 2026-12-09, on measurements from a throwaway branch with by-hand off-switches.
Nothing here changes ADR 0004: odds stay exact, and no estimate of the odds is shown in any
form.

**What was measured.** Ten goals the owner hits as Too big or slow (the Lucario sample's nodes
23, 26 and 67, the Festival Lead sample's node 25, Alakazam nodes 37, 119, 14 and 30), each
within 1,000,000 positions, all ten at once (times are for comparing columns only). They are
kept nodes of the positions baseline (M6b 38): the five Lucario and Festival Lead goals as
report fixtures, the five Alakazam goals as the real-node entries they already were. The
by-hand measuring test runs them the same way, printing each one's positions, odds to six
decimals and time (`MEASURE_CAP=1000000 cargo test --release --test measure -- --ignored
--nocapture`; the cap defaults to the page's), so every ticket of the session has a before and
after.

| Goal (deck) | Today | No thinning (searches and harmless plays off) | No thinning, the rest lumped |
|---|---|---|---|
| Lucario 23, Riolu and Makuhita (46) | `NotExact` | Too big | Too big |
| Lucario 23, Riolu (46) | 77,535 / 5.6 s | 4,185 / 0.3 s | 4,185 / 0.2 s |
| Lucario 26, 2 Riolu and Makuhita (42) | 398,961 / 33 s | 160,273 / 10 s | 160,273 / 11 s |
| Lucario 67, Unfair Stamp (26) | 72,915 / 22 s | 3,698 / 0.9 s | (switch too crude) |
| Festival Lead 25, 2 Applin (43) | Too big | Too big | Too big (not reached) |
| Alakazam-Dragapult 37, Kadabra and Dudunsparce (38) | 310,207 / 44 s | 95,039 / 9 s | 1,206 / 0.1 s |
| Alakazam-Dragapult 37, Abra and Alakazam (38) | 216,132 / 36 s | 97,519 / 12 s | 1,937 / 0.2 s |
| Alakazam-Mlucario 119, Dunsparce and Alakazam (28) | 190,258 / 48 s | 105,580 / 18 s | 3,488 / 0.5 s |
| Alakazam mirror 14, Abra (45) | Too big | Too big | 2,943 / 0.2 s |
| Alakazam-Gengar 30, Abra (40) | Too big | 415,609 / 33 s | 1,536 / 0.1 s |

What it showed:

- **Effect cards that are no outs are each tracked apart.** A card is harmless only if nothing
  reads it *and* its own effect moves no card (so it may be played as a thin); any other card
  that is no out is tracked as a class of its own, though no rule plays it. An Enriching Energy
  draw of 4 in the Alakazam deck has about 2,000 groups from some 14 such classes (Night
  Stretcher, Nighttime Mine, Rare Candy, Sacred Ash...), and 49 at most with them lumped, the
  odds equal to six decimals.
- **A decklist with a card that reads the hand's or deck's size has no harmless cards at all.**
  `Thin::new` gives none for it (right for the rules before a shuffle), and the harmless test
  at a draw goes through `Thin`, so every print is tracked: Festival Lead 25's one Lillie's
  Determination draw of 8 has 835,778 groups. The hands of a draw group have the same size, so
  counting cards together doesn't need that condition; only harmless plays do.
- **Thinning costs by its tracking, not its lines.** With rule 5's thinning search and the
  thinnable classes off, the answered goals took 2 to 20 times fewer positions. Rule 5 proposed
  no thin at all at five of the six goals that answered both ways, and their odds are equal to
  six decimals; Lucario 67 (3,445 thins) fell from 35.97% to 35.21%. The harmless plays before
  a shuffle cost little and are worth more there (off as well: 31.95%).
- **Lucario 23, Riolu and Makuhita, is two problems.** With thinning on it fails `NotExact` on
  Air Balloon at Lunatone's draw (the Tools limit rising after a Basic is benched). With it
  off the cost is depth: Fighting Gong's `Prizes` chance has 3,689 groups, each reaching its
  own positions (31,304 Lunatone draws two draws deep, 13 groups each at most).
- The unknown prizes in "enough" changed nothing; prints seen going back (#55) about halved
  Lucario 26 on top of the rest (160,273 to 87,827).
- Time per position ran from 0.07 to 0.3 ms, so the 250,000 cap is well over the 10 s it was
  sized for.

**Decided**, in build order:

1. **The rest at a draw.** A card is tracked only if it is a card the ways left need, an out
   not spent, a requirement card of one, or a card a line rule can play or read this turn.
   Everything else is **the rest** (`GLOSSARY.md`), counted as one number whatever its own
   effect and whatever the decklist. Outs are identified from the decklist at the start, so a
   card of the rest can't become an out later. "Harmless" narrows to the cards of the rest
   that may be played as a thin; thinning adds its classes on top only when it is on (the
   playable kinds before a shuffle, the thinnable classes). It replaces "any card whose own
   use this turn moves a card between zones" under "Tracked and harmless", with the argument
   rewritten. Acceptance: every kept odds equal to the last digit, no new `NotExact`, and
   these ten goals added to the positions baseline with their positions before and after.
   (The measuring switch lumped searches the rules do play at Lucario 67 and lowered its odds:
   "a rule can play it" has to be exact.)

   **Built in M6b 39** (`sure_outs::rule_plays`, `Rules::board_plays`; "Exactness", "Tracked
   and the rest"). A card a rule can play is every search of the deck and every recovery into
   the hand, whatever it finds, so Lucario 67's thinning searches stay tracked; the board rules'
   Stadiums, Tool discarders and Bench-room cards are tracked for the pieces' goals. The
   reference search's draws keep the old harmless test. Tests: `the_rest.rs` (two effect Items
   no rule plays counted with the rest at Lillie's draw, two groups, equal to the closed form and
   the reference; the same with a Supporter that reads the hand's size in the decklist). The
   ten goals at a cap of 1,000,000 (times on one machine, all ten at once), before → after:

   | Goal | Before | After |
   |---|---|---|
   | Lucario 23, Riolu and Makuhita | `NotExact` (Air Balloon), 68 s | `NotExact`, 64 s |
   | Lucario 23, Riolu | 77,535 / 5.2 s | 77,535 / 4.8 s |
   | Lucario 26, 2 Riolu and Makuhita | 398,961 / 32 s | 398,961 / 29 s |
   | Lucario 67, Unfair Stamp | 72,915 / 20 s | 72,915 / 18 s |
   | Festival Lead 25, 2 Applin | Too big | 314 / 0.0 s |
   | Alakazam-Dragapult 37, Kadabra and Dudunsparce | 310,207 / 44 s | 61,122 / 7.0 s |
   | Alakazam-Dragapult 37, Abra and Alakazam | 216,132 / 35 s | 40,070 / 5.0 s |
   | Alakazam-Mlucario 119, Dunsparce and Alakazam | 190,258 / 48 s | 28,337 / 5.2 s |
   | Alakazam mirror 14, Abra | Too big | 695,415 / 65 s |
   | Alakazam-Gengar 30, Abra | Too big | 216,532 / 23 s |

   Every odds that answered both ways is equal to six decimals. Alakazam mirror 14 is still
   over the page's cap: with the thinnable classes off it takes 93,125 positions, so what is
   left is thinning's (#81), for decision 2.

   Over the whole positions baseline (837 entries), recorded again: no odds moved but in float
   noise (at most 2.7e-14, groups summed in another order), 97 entries with fewer positions,
   720 unchanged, none with more (4.11M to 0.80M over the entries that answer both ways), and
   10 more answer within the page's cap (Festival Lead 25; Alakazam-Gengar 30's six goals;
   Alakazam-Dragapult 37's Abra and Dudunsparce, Kadabra and Abra, Kadabra and Dudunsparce).
   The full real-node run went from about 17 minutes to 44 seconds on 20 cores. No new
   `NotExact` in the no-refusals sweep.
2. **A thinning option** on the analysis (solver, WASM, page), a dropdown: "All thinning",
   "No thinning searches" (rule 5's thinning search and the thinnable classes off), "No
   thinning" (the harmless plays before a shuffle off too). Set for a whole analysis at the
   node where the goal is set (#81's grill). The default is "No thinning searches" while the
   owner explores; the page says under the odds when thinning wasn't fully checked. A cutoff by
   the cards left in the deck replaces the default later, from what the owner sees. This
   replaces "No setting turns thinning off" (2026-12-02, under "Sure-out groups and the rules
   before a draw"). **Built in M6b 40** ("The thinning option", below).
3. **The harmless-play limits err high** (Tools up to the Pokémon in play and the Bench room,
   and so on) and the per-case patches go. With "No thinning" there are no limits at all, so
   the cost falls only on the levels with thinning on.

   **Built in M6b 41** (#104; `Playable`, "Exactness", "Coarser keys", "The check"). Each limit
   is what the rest of the turn could still allow, never less the cards in hand; a later draw
   counts a kind an earlier group reached together with the rest while the hand holds its
   limit; a Stadium of the name in play counts with the rest (#54). Tests:
   `harmless_limits.rs` (the Tools board that was `NotExact`, a held Psychic Energy discarded
   to Ultra Ball's cost between two draws, a Stadium of the name in play with the rest, each
   never above the reference search; and a cost that discards a kind at its limit before a
   later draw, rightly `NotExact`, now the trace's and the report's board); `tests/report.rs`
   (Lucario 23's Riolu and Makuhita at "No thinning searches", the page's cap: Too big, no
   longer `NotExact`). The ten goals at a
   cap of 1,000,000 (times on one machine, all ten at once), before → after, positions:

   | Goal | All thinning | No thinning searches (default) | No thinning |
   |---|---|---|---|
   | Lucario 23, Riolu and Makuhita | `NotExact` → Too big (Fighting Gong's draw of 6, 51,154 groups) | `NotExact` → Too big (24,485 groups) | Too big (2,091 groups), unchanged |
   | Lucario 23, Riolu | 77,535 → 100,817 (4.3 → 5.5 s) | 23,185 → 35,167 (1.3 → 1.8 s) | 2,227, unchanged |
   | the other eight | unchanged | unchanged | unchanged |

   Every odds that answered before is equal to six decimals; none stops answering. Lucario 23's
   Riolu and Makuhita now fails on size, not exactness: Fighting Gong's `Prizes` chance keeps
   the playable kinds apart by their exact counts (a prized card is never drawn), 51,154 groups
   at "All thinning" against 2,091 at "No thinning", where no kind is kept apart.
4. **Waiting and Too big.** The page shows an estimated time left while a goal runs, with
   Cancel: the share of the line's draw groups finished, kept internally, against the time
   taken. No progress bar and no partial odds. The position cap stays as a high safety limit.
   A draw with more groups than the cap has left answers Too big at once, and Too big names
   the draw and its group count, in the Analysis report only (the page says just "Too big
   for now", owner 2026-12-10). **That half built in M6b 42, the estimate in M6b 43**
   ("Running it").
5. **Profiling** the cost per position on the slowest answered goals, with times before and
   after.

   **Built in M6b 44** ("Profiling"; no rule, group or odds changed). The costs found, as
   shares of each goal's time (timers on): working out the outs at each position (`requires`
   walking every script's effects once per print of the decklist, per-print counts across the
   zones, `Finds::kind` walking the effects again) 38 to 46% on Lucario 26, the mirror's node 14
   and Alakazam-Gengar 30; scans of the whole history (`stack_before` for the lockouts, each
   change's cards copied; `devolved_this_turn`, `play_turns`) 45% on Lucario 67 and the
   deepest nodes, which is why a position there cost four times as much; the position key of
   rule 2's searches' line, worked out twice at each decision, 9 to 30%; the engine's legal
   commands 6 to 27% (the same history scans inside). All fixed, exactly: each script's facts
   read once per thread (card scripts are static), the decklist's counts in one pass, the key
   worked out once, the history scans without copies, `devolved_this_turn` answered at once when
   no card that ever sat in a stack left play this turn, `play_turns` read once for evolving.

   The ten goals at a cap of 1,000,000 (all ten at once, times on one machine), the same
   positions and odds: Lucario 23 Riolu 5.4 → 3.2 s; Lucario 26 21.3 → 14.0 s; Lucario 67
   13.6 → 7.6 s; Alakazam-Dragapult 37 5.5 → 3.2 s and 4.4 → 2.5 s; Alakazam-Mlucario 119 4.7 →
   2.8 s; the mirror's node 14 42.7 → 28.0 s; Alakazam-Gengar 30 16.4 → 10.3 s (the nine answered
   goals 114 → 72 s); Lucario 23's Riolu and Makuhita, Too big, 58.5 → 39.4 s. A position now
   costs 0.03 to 0.10 ms (0.05 to 0.19 before); alone, 0.03 ms (Lucario 26, the mirror) to
   0.09 ms (Lucario 67), so the page's 250,000 cap is about 8 to 23 s natively. Every kept
   comparison and the positions baseline record the same positions and odds to the last digit.
   What is left is flat (each part under about 8% of a goal): the rules' own work at each
   decision, the outs' requirements per print, cloning the session (the record about 3% of
   it), the draw groups, and `devolved_this_turn` on Alakazam-Mlucario 119 (16% of 3 s).

**Deferred**: one round on what is kept apart before the first deck search (#55's prints
seen going back, and the `Prizes` chance's depth), measured again after 1 and 2; the thinning
cutoff; widening the positions baseline to goals like the ones asked on the page (two and
three names, counts above 1); re-sizing the cap to about 10 s after these.

The main measure is time; positions are reported beside it, since they don't always track it.

### The thinning option (M6b 40)

How much thinning the line rules try, set for a whole analysis at the node where the goal is
set, and never changed during the turn (`Thinning`, on the `Question`; the goal's `thinning`
in the Study). Three levels, a dropdown in the goal builder and on each goal card on the Replay
page (owner, 2026-12-10):

| Level | Thinning searches (rule 5's thin, rule 3's search played first) | Thinnable classes | Harmless plays before a shuffle | Playable kinds |
|---|---|---|---|---|
| **All thinning** (`all`) | proposed | kept apart | made | kept apart |
| **No thinning searches** (`noSearches`, the default) | not proposed | counted with the rest | made | kept apart |
| **No thinning** (`none`) | not proposed | counted with the rest | not made | counted with the rest |

A **thinning search** is any search played only to thin (owner, 2026-12-10, M6b 49): rule 5's
thin, and rule 3's search played first before a shuffle, which takes no card a way needs (what
it takes goes back into the deck with the hand unless it is played harmlessly). Below "All
thinning" rule 3's search is only kept; a search that takes a card a way needs is rule 2's and
stays at every level. A no-cost search that finds nothing useful ("Taking nothing") takes no
card out of the deck, so it is a harmless play, made at "All thinning" and "No thinning
searches", not at "No thinning"; below "All thinning" it takes nothing, with no option (taking
a card it can then bench is a thin), so it is one line and reads no class of the deck. The
harmless plays are rule 3's free thins, the same for every goal (#118, M6b 51): made at "All
thinning" and "No thinning searches" (a Bench or an attachment isn't a search), none at "No
thinning"; no new level. The costly thins (#121, M6b 53) are the same: valued at "All
thinning" and "No thinning searches", none at "No thinning". Each is an option, so it costs
positions where it is offered. Goals with pieces on the board keep the Basics apart at the two
levels with harmless plays, by #104's limits. The goal builder starts at
"No thinning" and the goal it adds is stored with the level picked; a goal stored without a
level reads as "No thinning searches" (the default while the owner explores; a cutoff by the
cards left in the deck may replace it later, "Deferred", above).

*Why every level is exact.* A level only drops lines, so its answer is the best of fewer exact
lines: never above the level before it, and exact for the lines it proposes. A class is kept
apart only for a line that reads it: the thinnable classes only for the thinning searches, the
playable kinds only for the harmless plays (`Playable`). With the line gone, the class is read
by no rule, so its cards are the rest, counted together ("Tracked and the rest"). The reference
search tries every line and has no option.

The page says under the odds when thinning wasn't fully checked, so a lower number is never
silent: the level's own name, "No thinning searches" or "No thinning" (owner, 2026-12-10),
nothing at "All thinning". Changing the card's dropdown reruns the goal, also while it is
running (for one taking too long). The Analysis report carries the level in
its goal; a report from before the option has none and reproduces at "All thinning", as it
ran. The kept comparisons, the report fixtures and the positions baseline run at "All
thinning".

Tests: Lucario node 67, "Unfair Stamp in hand", at each level (35.97%, 35.21%, 31.95%, as the
speed-up session measured; 34.74%, 34.06%, 31.95% since #119, with Gravity Mountain no longer
played to thin; no thinnable card kept apart below "All thinning", no harmless play
at "No thinning", Lillie's draw no wider at each level); the Damage Item board before a Draw 4
Supporter (the Blank Item board until #119; Lunar Cycle's draw keeps the Damage Items apart and plays them at "All thinning", not
at "No thinning"). The measuring test takes `MEASURE_THINNING`.

The speed-up session's ten goals at each level (cap 1,000,000, all ten at once, times on one
machine): positions / odds / time. "All thinning" is M6b 39's "after", unchanged.

| Goal | All thinning | No thinning searches | No thinning |
|---|---|---|---|
| Lucario 23, Riolu and Makuhita | `NotExact` (Air Balloon), 44 s | `NotExact` (Air Balloon), 2.3 s | Too big (Fighting Gong's draw of 6, 2,091 groups), 84 s |
| Lucario 23, Riolu | 77,535 / 99.909502% / 4.4 s | 23,185 / 99.909502% / 1.3 s | 2,227 / 99.909502% / 0.1 s |
| Lucario 26, 2 Riolu and Makuhita | 398,961 / 62.524005% / 21 s | 160,273 / 62.524005% / 11 s | 160,273 / 62.524005% / 11 s |
| Lucario 67, Unfair Stamp | 72,915 / 35.974933% / 13 s | 3,705 / 35.213407% / 0.9 s | 3,698 / 31.945855% / 0.8 s |
| Festival Lead 25, 2 Applin | 314 / 40.094404% / 0.0 s | the same | the same |
| Alakazam-Dragapult 37, Kadabra and Dudunsparce | 61,122 / 15.967670% / 5.3 s | 10,358 / 15.967670% / 0.9 s | the same |
| Alakazam-Dragapult 37, Abra and Alakazam | 40,070 / 48.721812% / 4.4 s | 12,709 / 48.721812% / 1.4 s | the same |
| Alakazam-Mlucario 119, Dunsparce and Alakazam | 28,337 / 21.200475% / 4.6 s | 11,460 / 21.200475% / 1.9 s | the same |
| Alakazam mirror 14, Abra | 695,415 / 46.157630% / 43 s | 93,125 / 46.157630% / 7.3 s | the same |
| Alakazam-Gengar 30, Abra | 216,532 / 78.886520% / 16 s | 23,318 / 78.886520% / 1.5 s | the same |

Only Lucario 67 loses odds below "All thinning"; the mirror's node 14 now answers within the
page's cap at the default. Lucario 23's Riolu and Makuhita was still `NotExact` at the two upper
levels (the Tools limit, decision 3) and Too big at "No thinning" (the `Prizes` chance's depth);
since M6b 41 it is Too big at every level (decision 3, above).

**M6b 49** made rule 3's search played first a thinning search. Tests: a Poké Pad and Draw 4
board, "Riolu and Mega Lucario ex in hand" (the Pad played for Makuhita and benched at "All
thinning" only: 3/5, 31/70, 46/126 by level), "Riolu in hand" (the Pad takes Riolu at every
level) and "Mega Lucario ex in hand" (the Pad taking nothing is a harmless play at "No thinning
searches" and is kept at "No thinning": 4/6, 4/7, 4/9). The ten goals, measured before and
after at each level: positions and odds unchanged everywhere, times within noise (Lucario 23's
Riolu and Makuhita still Too big at every level). None of them plays a search before a shuffle
only to thin below "All thinning".

**M6b 51** (#118) made rule 3's harmless plays one free-thin rule for every goal, read from the
ways left (`Thin::harmless_play` with `WaysLeft`); the board's own list (`pieces_thin`) is gone.
Tests (`free_thins.rs`, closed forms, each against the reference search): "Mega Lucario ex in
play" with Riolu Active benches a spare Makuhita and attaches the Energy (4 of the deck less
both), the same at "No thinning searches", neither at "No thinning"; with 2 Bench spots, "2
Riolu in play" keeps Makuhita in the hand and "Riolu in play" benches it; a Basic an out
requires only by name in play is benched while the Bench keeps room (owner, 2026-12-10): the
test-only Makuhita Draw Pokémon's Makuhita, then its Ability used (equal to the reference
search), and Solrock under Lunatone, whose Basic Fighting Energy (Lunar Cycle's cost) stays in
the hand; with 2 spots "2 Riolu in play" keeps Solrock in the hand; one Fighting Energy short
with one in hand, it is attached, never discarded to Lunar Cycle; the same boards with a goal
in the hand make the same plays. Lucario node 65 (the report): Solrock (its only unsupported
part is an attack, Cosmic Beam, so benching it is known) and Makuhita benched before Lillie's,
93.36% → 94.70% at "No thinning searches"; neither at "No thinning" (Lunar Cycle there would
discard the one card the goal is missing, so no play is made toward it: #122). The outs stay a
superset fixed for the turn (`outs::required`): Lunar Cycle is still one. The ten goals at each level: positions and odds unchanged, times
within noise. No kept odds moved but node 65's.

**M6b 52** (#120) made a Tool and a Stadium free thins for a goal with pieces on the board
(rule 3, `Thin::free_play`): a Tool whose card file only lowers a cost or changes what no way
reads (`free_effect`), while every Tool a way reads keeps a slot; a Stadium with such a card
file, while no way needs the turn's Stadium play or the Stadium in play (`free_stadium`). The
draw groups keep such a Tool apart up to the Tool room (`Playable`). Tests (`free_thins.rs`,
closed forms, never above the reference search): Air Balloon attached before a Draw 4 for "Mega
Lucario ex in play" (equal to the reference), at "No thinning searches" too, not at "No
thinning"; with "Brave Bangle in hand" in the goal, Air Balloon kept while Riolu's slot is the
last, attached with a Makuhita benched; the test-only Soft Test Stadium (damage only) played,
kept when the goal wants Festival Grounds in play, when a Light Test Stadium (a lower Retreat
Cost) is in the deck, and over a Light Test Stadium in play. Lucario node 65 (the report): Air
Balloon attached before Lillie's beside Solrock and Makuhita, 94.70% → 95.34% at "No thinning
searches" (57,102 → 57,111 positions); Gravity Mountain still goes back (no card file). The ten
goals at each level: positions and odds unchanged, times within noise. No kept odds moved but
node 65's.

**M6b 53** (#121) added the costly thins (rule 3, `ThinPlay::Costly`, `Rules::costly_thin`): a
play of a card no way left wants that takes or worsens what a way could use is valued made and
kept, the better kept (`LineRule::CostlyThin`, the kept option "Keep … for the shuffle"); one
after which the goal has no way left is never made (`Rules::no_way_after`). Tests
(`free_thins.rs`, closed forms, never above the reference search): the last Bench spot, benched
when Lunar Cycle is the way given up (until #122 the line rules didn't bench a drawn Solrock
toward it) and kept when the other alternative of "Mega Lucario ex in play, or Solrock in play"
wants the spot, at "All thinning" and "No thinning searches", no option at "No thinning"; the
test-only Heavy Test Tool ({C} more Retreat Cost) on Riolu (SCR-81) for "Mega Lucario ex in
play, or Makuhita in the Active Spot", kept with one Mega Lucario ex in the deck and attached
with four; Air Balloon onto the last Tool slot and the Soft Test Stadium with a Light Test
Stadium in the deck, both now made; "2 Riolu in play" with two spots and the Festival Grounds
goal, never made. A Stadium while one is in play stays no thin (the ways track every Stadium).
No kept odds moved and no kept node's positions changed. The ten goals at each level:
positions and odds unchanged, times within noise.

**M6b 54** (#122) gave a requirement of a way ways of its own ("Outs", "A requirement of a way
has ways of its own"; `Rules::requirement_play`, `LineRule::Requirement`). Tests
(`requirement_ways.rs`, closed forms, never above the reference search): the test-only Makuhita
Draw Pokémon board benches Makuhita and uses the Ability before the Draw 4 at every level,
for a goal in the hand and one on the board (22.9%, equal to the reference; #118's line rules
had 15.2% without the bench); Lunatone with Poké Pad in the hand and Solrock in the deck: Poké
Pad takes Solrock, Solrock is benched, Lunar Cycle used; one Bench spot left is kept for "Riolu
in play" and taken by Solrock for "Riolu in hand"; a met requirement and a spent way (Makuhita
Draw Pokémon used, Makuhita then evolved) propose nothing at "No thinning"; a board like
Lucario node 65 missing Mega Lucario ex, not the Energy, benches Solrock at every level and
uses Lunar Cycle after the draw. In `free_thins.rs`, Lunatone's board benches Solrock at "No
thinning" too, and the last Bench spot's kept line benches a Solrock the Draw 4 draws. Lucario
node 65 is unchanged (Solrock benched as a thin above "No thinning", in the hand at it). The
positions baseline: every kept real node's positions and odds unchanged (2,123,950 positions).
The ten goals at each level: positions and odds unchanged, times within noise.

**M6b 56** (#127, superseding #56) made the Tool and Stadium thins one rule for every goal,
judged by what the card does (rule 3, `Rules::thin_costs`, `PiecesTracked::stadium_ways`,
`Rules::recovered_for_a_way`, `Rules::stadium_play_kept_for_another`): a goal in the hand plays
a Stadium too; a Tool or Stadium is free unless, applied by the engine on this board, it lowers
what a way left can do (every alternative's ways); a Stadium thin is held back only for another
Stadium that is a way; a Stadium in play is replaced free, costly or never; the decklist-wide
"nothing takes cards back" check is gone from the line rules (the reference search's coupling
keeps it), recovery read from the outs not spent. `dead` no longer counts on another Stadium
replacing the one in play once the turn's Stadium play is made or none is left. The draw groups
track every supported Stadium for every goal (a goal in the hand's decklist with one Stadium the
line may thin counts it by its kind up to the turn's Stadium play, `Playable`), and keep a Tool
apart by its kind only when its card file only helps or is read by none. Tests
(`judged_thins.rs`, closed forms, never above the reference search): the Soft Test Stadium for a
goal in the hand and one on the board (each equal to the reference); Nighttime Mine with no Tera
Pokémon played, with a Tera Pokémon a way attacks with never played; Festival Grounds played,
and never when the goal wants another Stadium in play; a Stadium over one no way reads free,
over one a way's retreat reads costly (keeping wins with one Mega Lucario ex, playing with four),
over the goal's never; the Soft Test Stadium in hand against Festival Grounds in the deck under
the Mine, equal to the reference (awake, playing it reaches the goal at once; Asleep, both
lines are valued and keeping wins: Festival Grounds cures); #121's Bench example with 3 Solrock and 4 Basic Fighting Energy
in the deck, where keeping the spot wins; #56's seams (Air Balloon with Night Stretcher in the
deck for "Riolu in hand": free; with the Active's Energy a retreat would discard and Night
Stretcher in the hand for "Basic Fighting Energy in hand": valued both ways). In `free_thins.rs`
the Soft Test Stadium with a Light Test Stadium in the deck and over one in play are now free
thins; in `line_rules.rs` Nighttime Mine is played before Lillie's for "Riolu in hand". The
positions baseline: every kept real node's positions and odds unchanged (2,123,950 positions).
The ten goals at each level: positions and odds unchanged, times within noise.

### Order of the build

1. In hand moves onto the model with no rule changed: every kept odds equal (the small
   boards, the 812 real nodes, the report fixtures), the missed-lines list unchanged except
   where choosing again raises an `or` goal. Positions are recorded for the kept nodes from
   here on, and no node that answers today becomes Too big. **Built in two tickets: M6b 14
   and M6b 15 (below).**
2. The pieces' board rules move on: every M6b test still equals the reference search. **In
   play and Active built in M6b 16, Can attack in M6b 17 (below).**
3. The gaps: searches before the first deck search for pieces (**built in M6b 18**, below),
   `and` with In hand parts (**built in M6b 19**, below), the
   discard choice (**built in M6b 20**, below), attach-trigger draws (**built in M6b 21**,
   below); taking nothing at a search (**built in M6b 26**, below); a
   search for a card that clears a block (#65, which falls out of the getting rules: its
   tests). Then In play counts above 1 (#68), Energy attached goals (**built in M6b 23**,
   below), and the "Nothing stops
   it" no-way line (#64). Real nodes may answer Too big meanwhile.
4. The speed-up session (#60; held 2026-12-09, "The speed-up session" above), with a search
   classed by the pieces it finds (#47) brought in.
5. The M6b review (#32).

Throughout: nothing above the reference search, and no kept odds fall without the owner's
say.

**Built (M6b 14, `pieces.rs`, `rules.rs`): In hand as a piece.** A goal part declares its
pieces in one place (`pieces::alternatives`: the goal's `or`s spread out, each alternative its
pieces; so far the In hand piece, a goal with any other part still goes to `attack.rs`). The
line rules get, for the alternative they work toward, what its ways left need
(`pieces::Need`: which cards and how many; the In hand piece's one way is holding them, never
pruned, so its need is the same all turn). Everything else that read the goal reads
`pieces::Needs`, what the ways need of every alternative together: the outs (`outs.rs`), the
harmless test and the rules before a shuffle (`thin.rs`), the classes (`key.rs`, `inert.rs`)
and the draw groups (`sure_outs.rs`, which take the alternative's needs for their sure outs
and names). The goal itself is read only where it is checked (`Search::holds`: rule 1 and a
line's end), bounded (`ceiling.rs`) and by the reference search's own speed-ups. For a goal
not on the model yet `Needs` reads the goal's parts as before, until its pieces move on.
No rule changed: against the code before this step, the kept small boards, the 812 real
nodes and the report fixtures give the same odds in the same number of positions, and the
missed-lines list is unchanged.

One thing did change. An In hand `or` whose line needed a draw answered 0%: the draw groups
took their sure outs from the whole goal and valued no draw for a goal with an `or`. They
take the alternative's needs now, so an `or` is answered through draws, its searches aimed at
the alternative picked before the first draw and the goal checked whole (a card of another
alternative drawn still reaches it). No kept comparison has an `or`. Test: `line_rules.rs`
("Riolu or Solrock in hand" through Lillie's Determination, the closed form).

**Built (M6b 15, `rules.rs`, `Rules::chosen_again`): each draw group chooses again.** With an
`or` goal, the line from a draw group's example hand is worked out toward every alternative
and the best kept (the first of equals, in the goal's order, so a branch answered from the
table of draw values chooses the same when it is opened). The line before the first draw
still goes for one alternative, each tried at the root as before; the draw's groups are built
from that alternative's needs (its sure outs and names) and it stays in the draw's key. A goal
with one alternative (every `and`) takes the line as before, so no kept odds moved. Odds can
only rise: the line toward the earlier alternative is one of those compared. Tests:
`line_rules.rs`, "Hariyama or Basic Fighting Energy in hand" (Poké Pad finds only Hariyama,
Fighting Gong only the Energy; 121/126, the reference search and the closed form, where
committing gave 111/126), and the `or` of each kept small board's goal cards, never above the
reference search. On those, against committing: "tiny deck after the draw", Riolu or Mega
Lucario ex rose from 46.43% to 78.57%, the reference's; "blank Items before Lillie's" (now "Damage Items before Lillie's") and
"Lillie's with Pad, Gong and Ultra Ball" were already at the reference; "kit cards", Riolu or
Makuhita, is unchanged at 60.23% to the reference's 72.80%, a missed line, listed in
`missed-lines.json` (`"or": true`).

**Built (M6b 16, `rules/board.rs`): In play and Active on the loop.** In play goals (In play
parts of 1, alone, in an `or`, or in an `and` with In hand parts already met (any In hand parts since M6b 19), the scope M6b 09
had) are answered by the one loop; Can attack stayed on the whole-plan builder (`attack.rs`)
until M6b 17. The In play piece's ways and the Active piece's are spread out as the
goal's alternatives beside its `or`s, each a **put** (X from the hand, benched or evolving a
Pokémon in play; or Rare Candy) and, for the Active Spot, a **move** (X put onto the Active
Pokémon; a switching card; the retreat), so each draw group chooses again among them as among
the `or`s (M6b 15). A way's needs are read from the board at each step (`Rules::needs_now`):
X while it isn't in play where the way wants it, Rare Candy for that put, the switching card or
the Energy the retreat still needs; the getting rules find them like any card a way needs. A
way the board rules out (nothing in play X can evolve now, no Bench room for a Basic X and
nothing that can make room, an
Active that can't become X, a retreat made or out of reach) ends its line unreached.

The board rules come first at every decision, before the getting rules: bench X, evolve into
X, play Rare Candy (its choices take a Basic that skips to X, and X), then a switching card (its
Benched choice takes X) or the retreat. The attachment the retreat needs is made onto the
Active as soon as it can be, in every way toward the Active Spot: nothing else in an In play
goal reads the attachment, and the pieces' draw groups count an Energy in the hand as the one
the attachment will take. So before a shuffle a play toward a piece is never held back
("Board plays before a shuffle"), and where several compete (which Pokémon to evolve, which
Basic to bench) each is an option, valued. Bench room wanted by two alternatives (the last
spot, for Riolu now or Makuhita after the draw) is valued as each alternative's line, the
better kept. Before the shuffle, rule 3's thin is the free thin every goal shares (#118, M6b
51; a harmless Item, the Energy onto the Active when no way reads the attachment, a Basic no
way wants with Bench room to spare; until then M6b 10's list without the Basic); a search
played or kept and a Basic benched for its drawing Ability aren't built for pieces yet (step
3). The draws are split by M6b 10's
classes (`attack.rs`, `Rules::tracked`: the cards that can be X, Rare Candy, the switching
cards, the Energy the retreat needs up to the attachment's one card, the searches that find
them) with every In hand need's cards counted exactly, every alternative's together. The
outs and the piece with no way still come from the pieces' ways as M6b 09 built them, the
line not built (`attack::outs_and_no_way`). Tests: `in_play_piece.rs` and `draws_on_pieces.rs`
unchanged and equal to the reference search through the loop, and `in_play_loop.rs` (a Basic
benched and an evolution made before the Draw 4 Supporter; the last Bench spot contested
between "Riolu Active" and "Makuhita in play", both valued, the better one the answer on
each deck, equal to the reference and the closed forms).

**Built (M6b 17, `rules/board.rs`): Can attack on the loop; the whole-plan builder removed.**
Can attack goals (alone, in an `or`, or in an `and` with In hand parts already met) are
answered by the one loop, and `attack.rs` keeps only the pieces' outs and piece with no way,
the draw groups' classes and the thin before a shuffle. The Energy piece's board rules
(accelerate, attach), Nothing stops it and turning an effect off are each a board rule of its
piece ("Can attack goal (M6b)", "Line rules"). What the pieces lacked came from the getting
rules with no code of their own: the report's solver section and the table of draw values for
a Can attack goal, and a Basic benched to use its drawing Ability (Lunatone for Lunar Cycle).
Every M6b test still equals the reference search. Three lines read differently, the odds the
same: the Energy X needs goes on first, before the searches for a switching card (a board play
is never held back); each candidate for X is an alternative, so the line is the best one's,
not an options step naming each; an attach trigger's draw (Enriching Energy) is split into its
groups (each reaching) rather than one summed step. A draw that comes when the goal already
holds was still shown until M6b 21.

**Built (M6b 18, `attack.rs`): pieces before the first deck search.** In play and Can attack
goals answer before the player's first deck search too: the pieces' outs and piece with no way
read the pool (the deck and the unknown prizes together, `rules::known_deck`) as In hand's do,
and a search's `Prizes` chance makes the line as for In hand ("Built (M6a 09)"); they were
not answered yet before. Tests (`can_attack.rs`): Kieran found by Meowth ex's search for Mega
Brave, one Kieran prized unseen (1 − C(47, 4)/C(49, 6)), and Poké Pad finding a Solrock for
"Solrock in play", each equal to the reference search and the closed form.

**Built (M6b 19, `attack.rs`): an `and` adds its parts' pieces up.** An `and` of a part of
pieces (In play, Can attack) and In hand parts answers when the In hand parts don't hold yet:
the loop's needs were already the In hand needs beside the way's (`Rules::needs_now`), each
counted on its own, so the getting rules search for a missing In hand card like any card a way
needs, and a card can't serve twice (the goal is checked at the line's end: the Rare Candy
played to evolve isn't in the hand). Only the pieces' outs refused such a goal (M6b 09's
stopgap); now an In hand part not met adds its own outs (its cards, the searches that find
them) beside the pieces'. A shuffle-and-draw Supporter with In hand cards in the hand is offered
and valued like any other line: the cards go back with the hand and the draw groups count them
exactly. Tests (`and_in_hand.rs`, each equal to the reference search, the draws to their closed
forms too): "Can attack Mega Lucario ex and Rare Candy in hand" with the Rare Candy behind a
search (the test-only Item Search Item, with the `item()` filter) beside Switch, and one search
for two missing cards (0%); "Can attack Dragapult ex and Rare Candy in hand" with one Rare Candy
(0%: it can't serve twice) and a second behind the search (100%, one held); and the Draw 4
Supporter shuffling a kept Rare Candy back to draw for it and Switch, the best line, and drawing
for both when every Rare Candy is in the deck. The piece with no way sees that a kept card can't
serve a way too since M6b 25 (Dragapult ex with the one Rare Candy kept names the In play
piece). An In hand part with no way is named since M6b 22 ("No way, for In hand").

**Built (M6b 20, `rules.rs`, `Rules::discard_choice`): one discard choice.** Every cost
that discards by count goes through one choice, for In hand and every piece: a search's cost
(Ultra Ball), a drawing Ability's (Lunar Cycle, which may take requirement cards as before),
and a discard while thinning. It decides both whether the play is proposed (`Rules::pays`)
and what the discard takes. The spare cards (rule 6's) go in the section's order: cards no
way of any alternative reads, copies past what the line's ways can use, cards only another
alternative's ways read (`Rules::board_ways_name` for the pieces). When they run out, one
fixed pick: the card the line needs with the most ways back this turn (a card in the hand
whose search finds another copy in the deck, or that takes it back from the discard pile:
`Rules::ways_back`), its ways back never discarded with it. With none, the play isn't
proposed. Discards before a shuffle keep their own rule (`spare_before_shuffle`: everything
goes back into the deck). One gap the boards showed is closed with it: with no X in play yet,
the Energy piece's need (one card of the first symbol's group, while the attachment is
unused) is read already, so an Energy held for X is never spare and one discarded is found
again. Tests (`discard_choice.rs`, each equal to the reference search): Ultra Ball for Riolu
discarding the second Switch and then the Fighting Energy that Hilda finds again beside Mega
Lucario ex, 0% with no other Energy in the deck; and "Can attack Mega Lucario ex and Riolu in
hand", where Ultra Ball has only Hariyama spare and takes the Energy too, Hilda finding the
other with Mega Lucario ex (100%), and isn't played when no Energy is left in the deck (0%).

**Built (M6b 26, `rules.rs`, `Rules::takes_nothing`): taking nothing at a search.** The
deck-short case of M6a 20 (`Rules::deck_short`, its tests unchanged) is one case of the rule
("Taking nothing"); the other is a search whose finds are none of them useful
(`Rules::useful_finds`, the same test rule 5's thinning search uses). Taking nothing comes first
among options within 1e-12 of the best (`options_step`). Before a shuffle, a search that finds
nothing useful is played as a harmless play, taking nothing (`Rules::search_finding_nothing`),
for In hand and every piece. Each option at a decision now starts from the same rules' state
(the part a search is for and the modes before a shuffle, while paying for a draw and while
thinning): an earlier option's line no longer changes how a later option's choices are answered.
A search card a draw group's line plays taking nothing isn't one of its thinning cards (it takes
nothing out of the deck): at real node 67, Poké Pad taking nothing ties Poké Pad taking the last
Hariyama when Ultra Ball takes it instead, and the line now shows the first, its odds the same.
Tests (`take_nothing.rs`, each equal to the reference search): Poké Pad finding only Makuhita
before Lunar Cycle, taking it (1/3) over taking nothing (3/10), and with 3 cards left, both
100%, taking nothing first; Buddy-Buddy Poffin before the Draw 4 Supporter with one Bench spot
left, played benching nothing (4/n, n the cards the draw comes from), where Makuhita needs the
spot; and the test-only Card Search Item ("Search your deck for a card"), which takes Makuhita
and never offers taking nothing. No kept odds moved and no node became Too big; the 812 real
nodes visit slightly fewer positions (a search played before a shuffle with nothing useful to
find is no longer valued kept too), the report fixture of node 67 more (6,013 to 30,628: each of
its thinning searches now values taking nothing too). The positions baseline is recorded again.

**Built (M6b 21, `rules.rs`, `line.rs`): every draw an option; no draw after the goal
holds.** An attach trigger's draw was already a getting rule's draw for every piece (M6b 17):
with only a switching card missing, Enriching Energy is attached to draw for it, and beside a
shuffle-and-draw Supporter attaching it first and keeping it for after the Supporter are each
an option, valued by their groups. New: at a chance that deals cards with no card effect left
in the action (`Rules::goal_holds_whatever_is_drawn`), a goal that holds already ends the line,
reached: cards coming into the hand undo no goal, so the draw isn't shown and the line ends at
the play (Enriching Energy attached last), its action with no record node; the page shows the
play's row ("Attach Enriching Energy to Riolu") and "Goal reached". The summed "N others" step
is gone: the line rules never built it, and the reference search's tree (`Expand`, tests
only) now lists every outcome with a way, the first ones with their lines. Tests (each equal
to the reference search): `draws_on_pieces.rs` (Enriching Energy attached for Switch, 1 −
C(n − k, 4)/C(n, 4) for k Switch, its groups shown; beside the Draw 4 Supporter, attached first
the better option), `can_attack.rs` (Punch paid by Enriching Energy: the line ends at the
attachment, and the web fixture `solver-enriching-last-board.json`), and the page
(`Replay.can-attack-wasm.test.tsx`: the attachment's row, "Goal reached", no picker). No kept
odds moved.

**Built (M6b 25, `rules/piece_outs.rs`): outs and no way from the loop's ways.** The pieces'
outs, their piece with no way, the draw groups' classes and the thin before a shuffle are read
from the board's ways (`Rules::piece_answer`, `Rules::pieces_tracked`, `Rules::pieces_thin`),
not from M6b 09's candidates, which played each candidate for X out on a copy of the session;
`attack.rs` is gone, and what the board rules read of the card files is in `rules/way_facts.rs`.
A card kept for an `and`'s In hand part serves no way, so the piece with no way sees parts that
compete for one card: Dragapult ex with its only Rare Candy kept answers 0% naming the In play
piece (it named none). Against the code before, on every board of the solver's tests, the
outs and the piece with no way are unchanged except there, and with a second Rare Candy behind a
search the kept one in the hand is no longer listed as an out. The classes and the thin read
each goal part's ways as M6b 10's read its part, so no odds moved; the real nodes and the
report fixtures are In hand goals and don't reach them.

**The positions baseline** (`solver::positions`, `solver/tests/fixtures/positions.json`): the
line rules' odds on every kept node and the positions they visited, recorded from the code
before this step (each kept small board, each of the 812 real nodes within the page's cap,
each report fixture's job; 14 real nodes were Too big then and are recorded so). The tests
that run those nodes compare with it and **fail** when a node that answered at the baseline
no longer answers, or answers with lower odds. Otherwise they print the positions then and
now, the ten biggest rises and any odds that rose (`cargo test -- --nocapture`), so each later
step shows where the positions go. It needs no reference search, so it also covers the stale
games of the wide run. The default run takes the real nodes that answered within 5,000
positions at the baseline (743 of them, a few seconds); all 812 are
`cargo test --test solver_missed_lines -- --ignored --nocapture` (under a minute on 20 cores since M6b 39; its nodes run on every core and it prints the slowest), run at the
end of each step of the build. The baseline stays as recorded;
`PORYTOOLS_REWRITE_POSITIONS=1` records it again, on purpose (a kept node added or removed, or
a fall the owner accepts). **A card that changes moves the tests that hold it** (owner,
2026-12-11): when a card file is added or changed and a kept node's positions or odds move
because of what the card now does, record the baseline again and update the tests (a node
past the cap now expects Too big) in the same change; don't hold the card back for it. The
change notes which nodes moved. The report fixtures run one per thread, so the slowest sets the
time.

## The map of ways (M6c; decided, being built)

Owner grill, 2026-12-11 (#129). The decisions are in three ADRs and not repeated here:
[ADR 0009](adr/0009-solver-pillars.md), the seven pillars and how a session checks itself
against them; [ADR 0010](adr/0010-the-map-of-ways.md), the map (pieces, ways, needs narrowed
by the piece served, moves, the graph and its lookup, the catalogue, what the engine is asked,
free / costly / never); [ADR 0011](adr/0011-the-odds-are-a-range.md), the range (floor,
ceiling, one ranking, the 1 point width). This section holds the example and the build.

### The owner's example

The goal "Basic Fighting Energy in the hand", Night Stretcher in the hand, no Energy in the
discard pile, Lunatone and Solrock in play, Dudunsparce in the decklist. Each way with the
pieces it needs:

```
PIECE  Basic Fighting Energy in the hand
├─ WAY  Night Stretcher          needs: Basic Fighting Energy in the discard pile
│   └─ WAY  retreat              needs: Basic Fighting Energy attached to the Active,
│                                       the retreat not used this turn
├─ WAY  Lillie's Determination   (a draw)  needs: the Supporter not played this turn
├─ WAY  Lunar Cycle              (a draw)  needs: Solrock in play, a Basic Fighting Energy in
│                                                 the hand, Lunar Cycle not used this turn
└─ WAY  Run Away Draw            (a draw)  needs: Dudunsparce in play
    └─ WAY  evolve Dunsparce     needs: Dunsparce in play since before this turn,
        │                               Dudunsparce in the hand
        └─ WAY  Night Stretcher  needs: Dudunsparce in the discard pile
```

- Night Stretcher's own text takes back "a Pokémon or a Basic Energy"; as a way to this
  piece its need is narrowed to a Basic Fighting Energy.
- Lunar Cycle and Ultra Ball are not ways to "Basic Fighting Energy in the discard pile"
  here: discarding one from the hand needs the piece at the root. Attaching one from the hand
  before the retreat is out for the same reason, so only Energy already attached counts.
- Lunar Cycle is still on the map as a draw, and its cost needs the card the goal wants.
- Night Stretcher is two ways. With one copy they conflict, so using it for one is a costly
  play, unless the path it completes is certain and meets the goal.
- Air Balloon attached to the Active can lower the Retreat Cost to nothing: the retreat then
  moves no Energy to the discard pile. The engine gives the cost; the map after the play shows
  the Night Stretcher way dead, so attaching it is costly, or never if no other way is left
  (the example #129 began with).
- Drawn in the graph's form, each piece and way is one node and a draw has nothing under it:
  the picture is in ADR 0010.

### The build

Beside the old solver, which keeps answering until step 5 (nothing is pushed before then).

1. **The core, no draws.** The catalogue, the graph, the lookup, the engine as judge, certain
   paths, both lines valued when two ways conflict, and a text dump of the map and of every
   line found (for debugging; a dev-only page follows step 2, a view for players comes later). One goal: "X is Active". Small
   boards with every card already in the hand or in play, each answer 0% or 100%: the retreat;
   Switch and Kieran; Pecharunt ex's Subjugating Chains (a switch is a way when X passes its
   filter on this board, whatever card gives it); Air Balloon and a Stadium that lowers the
   Retreat Cost (this replaces #128); Energy Switch paying the Retreat Cost (new card file);
   Run Away Draw taking an Active Dudunsparce out of play, X promoted; Latias ex's Skyliner
   (new card file). Getting there already needs the other kinds of piece as needs (Latias ex
   benched, Energy attached to another Pokémon), so they are in the core from the start.
   **Built so far (M6c 03, the tracer; M6c 04, a way's unmet piece has ways of its own; M6c
   05, costs and refusals come from the engine; M6c 06, searches and recoveries as ways; M6c
   07, draws on the map; M6c 08, the answer is a range; M6c 15, a switch is a way to the
   Retreat Cost paid):**
   `solver/src/solver/map/`, entry point `map::map_answer(&Question)` (the site's solver's
   inputs: record, node, goal, settings; run to the end) and `map_answer_with(&Question,
   Limits)` (stopping at a width or a position budget), for "X is Active" this turn, beside
   the site's solver, which it doesn't change.
   - *The pieces* (`graph.rs`): a Pokémon of a group in the Active Spot, on the Bench or in
     play; a card of a group in the hand; a card of a group in the deck as the player knows
     it (among their unseen cards, `in_deck`: the decklist less every card of theirs known to
     be elsewhere, so their unknown prizes too until their first look at their deck); a card
     of a group in the discard pile (public); a card of a group attached to the Active or to
     a Benched Pokémon; the Retreat Cost paid (the engine works the cost out from the whole
     position, `Session::retreat_cost_paid`: a piece **judged by the engine**); and the
     limits of the turn: the retreat not used, the Energy attachment not used, the Stadium
     play not used (`stadium_played_this_turn`; the three never again this turn once false),
     a card of a group the Stadium in play (either player's), the Stadium in play not used
     this turn by the player (`stadium_used_this_turn`; or none in play; a Stadium played
     after it is another card, so it can hold again),
     a once-a-turn Ability of a print not used (one of that print in play hasn't used it, or
     none is in play), a Bench spot free (`bench_limit`). Whether each holds is read from the
     position.
   - *The catalogue* (`catalogue.rs`): every Trainer's script, Ability and attach trigger of
     the decklist is read (costs, steps, and each mode of a "Choose 1" with the mode noted);
     an effect has an entry when its DSL word says what it moves (`Effect::moves` in
     `facts.rs`: the player's own switch, Bench → Active Spot and Active Spot → Bench through
     its filter; a card moved between the player's Pokémon, attached to a Benched Pokémon →
     attached to the Active and back, through its filter; a search, the deck or the discard
     pile → the hand, the Bench or the deck, through its filter, so a deck search and a
     recovery are one word read the same way; a card from the discard pile → attached to a
     Benched Pokémon, through its filter; a discard from the hand → the discard pile, through
     its filter, so a discard cost is an entry of its own beside its card's other steps; a
     draw, the deck → the hand, whichever cards come off it; a switch's Active → the Bench
     through its own filter, and a switch of "their Active Water Pokémon" needs a Pokémon
     passing that filter in the Active Spot, by its text; "this Pokémon" with its attached
     cards, from where it is in play → the deck, for the Pokémon whose Ability it is). A
     move of "this Pokémon" needs it at that place, and one out of play from the Active Spot
     also moves a Benched Pokémon → the Active Spot: the rulebook's promotion when the Active
     leaves play (Run Away Draw used by an Active Dudunsparce). A once-a-turn Ability also
     needs "its Ability not used"; an attach trigger needs its card in the hand and the turn's
     attachment not used (only that attachment fires it, `docs/engine.md`, "Attach
     trigger"); a Stadium's "Once during each player's turn" script (`useStadium`) needs the
     card to be the Stadium in play and the Stadium in play not used. What a card does to a cost (a continuous effect's
     `retreat_cost(…)`, of an Ability, a Tool or a Stadium) is **never read**: the engine
     gives the cost (below). The actions of the game are entries of the same shape
     (rulebook): the retreat (needs the retreat not used and the Retreat Cost paid; moves the
     two Pokémon and attached Energy → the discard pile), the turn's attachment (needs the
     attachment not used; an Energy card from the hand → attached to the Active or to a
     Benched Pokémon), benching (needs a Bench spot free; a Basic Pokémon from the hand → the
     Bench), evolving (an Evolution card from the hand → the Active Spot or the Bench, onto
     the Pokémon it evolves from; its filter "an Evolution Pokémon"), a Pokémon Tool from the hand → attached to the Active or
     to a Benched Pokémon (how many Tools a Pokémon takes is the engine's), a Stadium from the
     hand → the Stadium in play (needs the Stadium play not used). A Trainer's entry needs
     the card in the hand, an Ability's the Pokémon in play. The effects a `When` or a coin
     flip runs are entries too: the condition and the chance are the engine's, when the play
     is proposed.
   - *The map* (`graph.rs`): a way serves a piece when one of its moves ends at the piece's
     place (for "in play", a move into play from outside it), or when its entry makes the
     piece; it then needs the same cards, narrowed by the move's filter, where the move takes
     them from ("Pawniard passing Subjugating Chains' filter on the Bench"; "a Basic Energy
     attached to a Benched Pokémon"), and for evolving also a Pokémon at that place named as
     what those cards evolve from (the card data's "Evolves from", over the decklist's
     prints). So a search is a way to every piece its filter, narrowed by that piece, can
     meet ("Pecharunt ex passing Ultra Ball's filter in the deck"), and a recovery the same
     from the discard pile; a card in the deck counts as able to arrive while a search or a
     draw is left (its piece holds while the player's unseen cards hold one), and a card in
     the discard pile has ways too (a discard cost needing it in the hand, the retreat
     discarding it from the Active). A search whose filter passes no card a way needs has
     only needs no card can meet, so it is never played. A piece judged by the engine (the
     Retreat Cost paid) is served by **any move that puts a card into play or onto another
     Pokémon** (onto a Pokémon, onto the Bench,
     evolving, the Stadium), of any card the move passes: the attachment, Energy Switch, a
     Tool, a Stadium, benching, evolving; and by **any move of a Benched Pokémon to the Active
     Spot** (M6c 15), since the piece reads whatever Pokémon is Active: a switch of any
     source (Switch, Surfing Beach's use, Subjugating Chains) and the promotion when the
     Active leaves play (the retreat needs the piece itself, so it is never one). Such a way,
     once the card is where its move takes it from, is **judged by the
     engine on a copy of the position** (`Session::with_card_put`: the card put there, or the
     Benched Pokémon switched with the Active, nothing else done) by the same code as a card
     in play: it is alive only when, for some card
     passing its need and some place it can go (each Pokémon at the move's place; for
     evolving, one its "Evolves from" names; for a switch, the Benched Pokémon passing its
     need, each brought up), the engine finds the Active fewer Energy short
     of its Retreat Cost (`Session::retreat_short`), else dead ("no nearer"). So Air Balloon
     onto the Active, a Stadium that lowers the cost and Latias ex benched for a Basic Active
     are ways with nothing written for them, Air Balloon onto a Benched Pokémon or Latias ex
     for an evolved Active are dead, and a Tool that raises the cost only makes the need
     bigger. A way whose card isn't there yet is judged once it is (a card in the discard
     pile is put from there on the copy; a card still in the deck isn't judged yet, so a
     search straight onto the Bench for this piece is dead "no nearer"). A need that
     doesn't hold is grown in turn, with the same kinds of piece wherever they sit: lines of
     several plays. **A draw** (a move of whichever cards come off the deck) is one way to
     every piece that wants a card in the hand, whatever gives it (a Supporter, an Ability,
     an attach trigger), with nothing under it: its need of a card of the piece's group in
     the deck, as the player knows it, is read from the position and never grown. A way that would need a piece above it on the path, or that piece
     narrowed (the same cards at the same place passing more filters, which holds only when
     the piece above does: Ultra Ball discarding "a Basic Fighting Energy passing Night
     Stretcher's filter" from the hand under "a Basic Fighting Energy in the hand"), isn't
     followed there; a
     piece reached by several paths is grown on each (once per set of pieces above it), so a
     way skipped on one path is still followed on another, and each way is one node. The
     lookup gives each print the pieces it meets and the ways it is. Alive, unmet and dead
     are worked out from the position; "dead for the turn" when the failed piece is a limit of
     the turn spent (the retreat, the attachment or the Stadium play used).
   - *The lines* (`lines.rs`): each need made first (by its best line, at each end of the
     line before it), then the way's command proposed to the engine; a mode is answered by
     the entry's, a Benched Pokémon by the need's cards, an attached card by the need's cards
     at its place and the Pokémon it goes to by the place of the piece served, a search's
     card by the need it takes from (a card passing it, else the fewest the search allows), a
     discard (a cost, or the Energy for the Retreat Cost) by the piece served when that is the
     discard pile, else the cards the lookup knows least (the fewest ways it is, then the
     fewest pieces met, so a card that is a way is kept; M6c 15), any other choice by
     its first allowed answer (which Energy pays the Retreat Cost: valued when a goal reads
     it). **A chance step** on a play (the player's draw, the `Prizes` chance of their first
     deck search, a coin flip) branches over its **draw groups, keyed by the lookup**
     (`chance.rs`; "Draws on the map" below): an outcome per count of each set of prints
     counted together, its chance the closed form, hypergeometric (summed from the engine's
     outcomes when the deck's split is weighed). The engine runs the rest of the play (Run
     Away Draw shuffles Dudunsparce away and a Benched Pokémon is promoted, whatever was
     drawn). **After the play the map is read again** at each outcome, from the goal, with
     the player knowing what the step gave (`Lines::value`): no play before a chance step
     depends on its outcome, and the line from there is the map's best for that hand. A
     line's ends are where the goal holds, its odds their chances summed; an outcome where a
     play is refused or no way is left has no end. So a search before
     the player's first look at their deck is valued over where the card is, prized or
     not, and never clairvoyant: what it finds is what the deck, as the player knew it,
     holds. A way to a piece
     judged by the engine is played with the card and the place the engine found on the copy
     (the Tool's Pokémon), and dropped before it is proposed when none brings the piece
     nearer. A way whose play leaves its piece short (one Energy of a Retreat Cost of
     two) is followed by the piece's later ways in the map's order from there (the
     attachment, then Energy Switch), at each end where it is short. A refused play or a
     need undone by a later one drops the line at that end: an effect in play that stops a
     play (the Active can't retreat) isn't on the map, the engine refuses it and another way
     is followed. The best line is taken: the highest odds, then the fewest plays to its
     likeliest end; the line shown is that end's plays (a chance step's outcome among its
     moves). Every way to a piece is tried and the best kept, so **two ways that conflict**
     (one moves away what the other needs: Ultra Ball's discard taking the Switch, a draw
     that shuffles the hand back) are each valued when neither is certain, and the better
     kept. None is 0%, naming the goal piece when no way to it is left. An attach trigger is
     played by the turn's attachment of its card, onto the Active; triggered Abilities (on
     benching, on evolving) are in the catalogue but not proposed yet.
   - *The range* (`lines.rs`, M6c 08; ADR 0011). A line's plays stop at its first chance
     step: what follows is the map read again at each draw group, so a line is either one
     with no chance step (one end, worth 1 where the goal holds) or one ending in a chance
     step (worth its groups' chances times what each is worth). The answer is a tree: a
     **read** of the map at a position is the best of its lines; a chance step is the sum of
     its groups, each weighed by its chance; a group is **open** until valued. Each node has a
     floor (open groups worth 0) and a ceiling (open groups worth 1, and a read never more
     than the goal's ceiling at its position, `ceiling.rs`, the same function the site's
     solver's ceiling stop uses: the chance the goal's cards aren't all prized). They meet when
     nothing open could move the answer. **A need made by a line ending in a chance step** is
     a line of its own beside the need's line with no chance step (which the way goes on
     from): each is an option at the read, since nothing is played after a chance step but
     the map read again from the goal. A chance step reached through several pieces with the
     same moves is one line, kept once. **One ranking**: the open groups by the chance of
     reaching them (the product of the chances on the way from the start) times their gap
     (all of it, 1, as nothing is known of an open group); the top one is valued next: its
     outcome called, the rest of the play driven, and the map read again there, every way
     from that position followed at once (they share its chance and its gap, so they tie in
     the ranking). A group under a line whose ceiling is no more than its read's floor can't
     move the answer and is never valued. **It stops** when the ceiling less the floor is
     under the width (`Limits::width`; `WIDTH`, 1 percentage point, to start), when the
     positions (each play proposed, each group valued) reach the budget
     (`Limits::max_positions`; a read once begun is finished), or with nothing open that
     could move the answer (`Stop::Explored`), and says which (`MapAnswer::stop`). **What was
     left out** (`MapAnswer::left_out`): the open groups that could still move the answer,
     by the plays to their chance step, with how many and their chance of being reached.
     **The line kept**: at each read the line with the best floor, fewer plays to its
     likeliest end only breaking a tie (#147 default 4); the line shown is its likeliest end.
     The thinning levels are untouched; nothing is sampled.
   - *The dump*: pieces, ways (needs, moves, what it makes, status), the lookup, every line
     tried and the answer (the range when the floor and ceiling differ, where it stopped, and
     what it left out); snapshot `solver/src/solver/tests/map_active_switch.txt`.
   - *Checked* (`solver/src/solver/tests/map_active.rs`, `map_ways.rs`): the retreat paid,
     Switch, Kieran's switch mode, the retreat used (0%) and X already Active; the retreat
     paid by the turn's attachment (twin: the attachment made, 0%), by Energy Switch (twin:
     only a Special Energy on the Bench, 0%), by both together; Latias ex benched for a Basic
     Active (twins: the Bench full, an evolved Active, 0%); Subjugating Chains for a Benched
     Darkness Pokémon, one benched from the hand first, and Pecharunt ex benched from the
     hand first (twins: X not Darkness, X Pecharunt ex, 0%); X evolved on the Bench then
     switched up, or switched up then evolved (twin: the Pokémon it evolves from benched this
     turn, 0%). Each never above the reference search and never below the site's solver at
     every thinning level; on the Energy Switch, attachment-and-Energy-Switch, Latias ex and
     Subjugating Chains boards the site's solver gives 0% and the map 100%, as the reference.
     `map_costs.rs`: the Active one Energy short with Air Balloon in the hand, and with a
     Stadium that lowers the Retreat Cost (the site's solver 0%, the map and the reference
     100%; twin: neither, 0%); a Tool on the Active raising the cost past what can be paid,
     with Switch (Switch is the line) and without (0%; twin: no Tool, the attachment pays);
     the Active unable to retreat after Clinging Bite, with Switch (the retreat refused,
     Switch is the line) and without (0%).
     `map_switch_cost.rs` (M6c 15): Snover Active 3 short of its Retreat Cost, Marill (a
     Water Energy attached, Retreat Cost 1) and Riolu Benched, "Riolu is Active": Surfing
     Beach played from the hand, used to bring up Marill, then the retreat into Riolu (100%);
     the same with Surfing Beach already in play, and with the opponent's Surfing Beach in
     play and none in the player's deck; twin: Wailmer Benched instead, 3 short as Snover is,
     the Surfing Beach way dead "no nearer" (0%); Switch in the hand: Switch to Riolu is the
     line, Switch as a way to the Retreat Cost paid is in the dump. The site's solver gives
     0% on the Surfing Beach boards, the map and the reference 100%.
     `map_searches.rs`: Pecharunt ex searched for by Ultra Ball, benched and Subjugating
     Chains used, after a first look at the deck (100%); the same before the first look, the
     one copy possibly prized (1 − 6/52, closed form); Poké Pad, whose filter passes no
     Pokémon with a Rule Box (0%, never played); Switch taken back from the discard pile by a
     recovery (twin: no Item there, 0%); Switch drawn by a draw Supporter (46/52 · 4/51,
     closed form). On the two Ultra Ball boards the site's solver gives 0% and the map the
     reference's odds; elsewhere all three agree. The owner's example's discard pile
     piece (`graph.rs` tests): the retreat is its way, Ultra Ball's discard isn't.
     `map_draws.rs` (prizes face down, so a card drawn is any of the unseen cards): Switch
     drawn by Gwynn's 3 cards (two in the deck, 1 − C(50,3)/C(52,3)), by Draw 4 Supporter
     after it shuffles the hand back (summed over how many are prized), by a Basic's Ability
     that draws 2 and by Enriching Energy's attach trigger that draws 4; Run Away Draw used by
     an Active Dudunsparce, Riolu promoted (100%); Dudunsparce drawn by Gwynn, evolved from
     the Active Dunsparce and Run Away Draw used (3/U); Ultra Ball and Draw 4 Supporter
     conflicting over the Switch for "Riolu or Pawniard is Active", each winning once (Ultra
     Ball with cards to spare for its cost, 1 − C(6,2)/C(52,2); the draw when its cost must
     take the Switch). Each equal to its closed form and to the reference search, and never
     below the site's solver (0% on the Gwynn, Run Away Draw and Dudunsparce boards). The
     draw groups (`chance.rs` tests): two prints meeting the same pieces are counted
     together; a Fighting Energy kept apart while the attachment is unused is counted with the
     other cards once it is used. `solver/tests/map_real_nodes.rs` (by hand, some minutes,
     `--ignored`): on a sample of the kept real nodes, "X is Active" for each Benched Pokémon
     and each Pokémon the node's goals name. The last 2 kept nodes of each game pass or
     fail: every chance step met valued (no exactness refusal), the range stopped at the 1
     point width or the budget of 20,000 positions (M6c 08; before it, a draw of many cards
     was too big with every group valued: Lillie's Determination drawing 8 on one node,
     192,075 outcomes), and the reference search's odds inside the range (the reference
     within its own cap of 2,000,000 positions; a node too big for it is reported as not
     compared). The earliest kept node of each game is a timing
     probe, reported and never failed. Each answer prints a row (`map_answer_timed`): the
     map's pieces and ways and its build time apart from the valuing time. The build has its
     own cap, 60 s (`Map::build_by`'s deadline); a build that hits it answers Too big and is
     flagged as needing optimization. No time threshold otherwise: the owner judges the
     times. The sweep over every kept node is a later ticket's. First run (M6c 07): the
     Mega Lucario ex game builds in 0.3 to 5.6 s (103 to 117 pieces); on the five Alakazam
     games every map not already true hits the build cap, having grown 526 to 572 pieces and
     258 to 301 ways by then (the same piece grown once per set of pieces above it), so the
     sample checks nothing there until the build is made faster.
     `map_range.rs` (M6c 08): every board above, run to the end, has its floor and ceiling
     meet (`map_active::checked`). Gwynn drawing 3 with one Switch among the 52 unseen cards:
     two groups, Switch drawn (3/52) and the other cards (49/52, last in the chance's order);
     stopped after one group, the likelier is the one valued (floor 0, ceiling 3/52). Enriching
     Energy drawing 4 with 2 Switch and a Draw 2 Pokémon among them (two chance steps): at a
     budget of 20 positions, at the 1 point width (before the end) and at 5 points (fewer
     positions than at 1), the reference's odds inside the range and the kept line making the
     goal; at every budget from the first read to the end the floor never falls and the
     ceiling never rises. A second Draw 2 Pokémon uses its Ability when the first already has
     (the play takes a Pokémon of the print that hasn't). First run (M6c 08), the Mega Lucario
     ex game's sample: node 149 explored at 100% in 31 positions; node 125 stopped at the
     width, 0% to 0.70% in 7,279 to 11,468 positions (3.4 to 6.2 s), the reference 0%.
     **Missed lines found** (M6c 08, the reference above the map run to the end; a question
     for the owner on #152, ADR 0009's "No silent dead ends"): a Draw 2 Pokémon drawn after
     another of its print used its Ability isn't benched to use its own (the piece "its
     Ability not used" has no way: benching another of the print isn't one); Gwynn discards
     the fewest Pokémon it allows, so it never draws 6.

   **Draws on the map** (M6c 07). A drawing effect is one way to every hand piece, read from
   what the effect does (a draw move), so a Supporter, an Ability and an attach trigger are
   the same kind of way. The draw for the turn, when the analysis starts before it (a later
   horizon), is valued the same way: its groups, and the map read at each. Its outcomes are counted in **draw groups
   keyed by the lookup**: each print of the chance's pool gets a key, the pieces it meets
   and the ways it is, counting only the ways that are **live** (reached from the goal
   through ways not dead for the turn) and the pieces they need; prints with one key are
   counted together, prints with an empty key (the lookup doesn't know them, or only by ways
   dead for the turn) are "other cards", and a print that a live way may put into play or
   onto a Pokémon (it meets a piece in play, or the need a way moves into play) is kept
   apart by print. Each group's chance is the closed form; the play goes on with one print
   of each counted set (the first in the pool's order).

   *Why that is exact.* The odds are exact for the lines tried when every print counted
   together would give the same odds from there, for every line the map can propose:
   - the map's plays pick cards only by its pieces' groups (a need's cards, a search's
     filter narrowed by the piece, a discard by what the lookup knows), and prints with one
     key pass the same live groups, so every pick treats them alike;
   - the map plays a card's own effect only when the card is the source of a way, and two
     prints are never the source of the same way, so prints counted together are the source
     of no live way: neither is ever played;
   - a card the map may put into play is kept apart, since in play the engine judges it by
     its own text (its Retreat Cost, its Abilities); a card counted together stays in the
     hand, the deck or the discard pile, where its text does nothing;
   - a way dead for the turn needs a limit of the turn already spent (the retreat, the
     attachment, the Stadium play), which no later play makes hold again, so it is never
     played after the chance step, and the pieces only it needs are never wanted: leaving
     them out of the key changes no line.
   So each outcome's line, played with the counted set's first print, has the same odds as
   with any other print of the set, and the group's chance is the sum of its outcomes'
   chances. (The reference search keeps every print apart; the tests check the two agree.)
2. **Draws and the range.** Draw groups keyed by the lookup (built by M6c 07), searches
   (built in step 1 by M6c 06), the one ranking, the floor and the ceiling, the 1 point width
   (built by M6c 08). Still "X is Active": Pecharunt ex searched for,
   Dudunsparce drawn. After this step the speed and how fast the range closes are measured on
   real numbers.
3. **The other goals as roots.** In hand, In play, Energy attached, Can attack.
4. **Free plays and the settings.** Free / costly / never for the plays that serve no way
   (thins), and the thinning levels as a filter on which plays are proposed.
5. **Removal.** The old line rules, the five readers of ways (`outs::required`,
   `PiecesTracked`, `BoardWays`, `WaysLeft` with `Rules::thin_costs`, and `thin::change` /
   `lowers_for` / `free_effect`) and the sections here that describe them.

**Checked at every step,** on the kept nodes and the small boards: the floor is never above
the reference search; the ceiling is never below it; the floor is never below the old
solver's odds at the same thinning level. A node that fails the last is a line the map lost,
explained before the step lands. The ten goals' positions, odds and time are reported before
and after, as for every solver ticket.

**The first ticket** is ADR 0009's by-kind count: the test and its first list, sorted into
reads that are plainly a limit of the game and reads that need the owner's judgment (built:
`solver/tests/by_kind_reads.md`).

## The line tree

The answer from a node is a **line tree**: at each of the player's decisions the options the
line rules offered, each with its odds, the best first; at each chance step its draw groups,
each with its chance and its odds after. Each path is a line, opened as a branch of the record
in the replay viewer (chance nodes marked `called` internally; the UI says "if you draw…").

**Shown one line at a time, never nested** (owner, 2026-12-03; the rule is in
`docs/ux-guidelines.md`): rows top to bottom, one action each, in its log sentence.

```
Bench Meowth ex, take Lillie's Determination
[ Ultra Ball before Lillie's · 87% ▾ ]     options: Keep Ultra Ball · 85%
Ultra Ball → Lunatone
[ Bench it · 87% ▾ ]                       options: Keep it in hand · 86%
Play Premium Power Pro
Play Lillie's Determination, draw 8
[ One search, no goal card · 12% → 64% ▾ ] every group, chance then odds
Fighting Gong → Riolu
Lunar Cycle, draw 3
[ A search · 41% → 100% ▾ ]
```

- A **decision** where a rule offered options is a picker: the option shown and its odds;
  picking another rewrites every row below. A choice that exists only under one option
  appears only when that option is picked.
- A **chance step** is a picker over its draw groups, named by their outs ("Riolu, a search
  for Solrock", "No outs"), each with its chance and its odds after, and one example hand
  under the picker. The groups with no way to the goal are one entry, "No way to the goal",
  which ends the line; a group with no outs drawn can still reach (a drawing Ability).
- **The default line**: the best option at each decision, and at each chance step the
  likeliest group that can still reach the goal.
- The solver values every option and group up front, so switching is instant. The line shown
  is what opens on the board, dealing one concrete hand of each group picked.

A **Study** (owner, 2026-11-30) saves the goals set at a record's nodes (each with its horizon)
with the player's notes, never the results or trees: whoever opens it reruns them, and the
seeded solver gives the same answer as long as card support hasn't changed since.

## Your play vs. best play

After the line tree (M7): for each decision the player actually made in the turn, the odds
after their play beside the best line found from before it ("You played Ultra Ball first: 58%.
Best line found: Lillie's first, 66%"). The solver starts from any node, so a play no line
rule would propose still gets a value, from the node after it. One solve per decision, so it
runs on request.

## Reporting

- The headline is a plain percentage (whole percents, "<1%" and ">99%", 0% and 100% only when
  exact), with "Best line porytools found" under it, then the outs and **Not considered**
  (cards no line rule classifies, and unsupported cards, treated as blank), marked inside the
  line tree too, and how many cards aren't reviewed yet (draft). The plain replay board shows
  no marks.
- A position that includes cheats gets an asterisk.
- Each chance step shows its chance ("if you draw Rare Candy: 34%"), worked out from what the
  player knew.
- **Report issue** on every answer ("Missed lines").

# Reference search (tests only)

The exhaustive expectimax of M6, kept in the crate as the reference the solver is compared
with (owner grill, 2026-12-03). It no longer runs on the site, and no new speed-up work goes
into it. A test that runs it for more than a minute never runs automatically: a bigger run
needs the owner's OK, with its estimated time stated first. Everything below is as M6 left it,
including its own rules ("search the engine's full commands", "one solver stays"), which apply
only to this reference; the line rules' are above.

## The numbers

### Expectimax: the answer

At each of the player's decisions take the best option; at each chance step average over
what could happen given what the player knows (prizes unknown, deck order unknown after any
shuffle; draws from an unknown deck as in `docs/engine.md`, "Draws from an unknown deck").
It is exact; the site runs one search a goal within a position cap ("Running it", above).
The headline is this optimal-play number, with its **line tree**.
No range (owner, grill 2026-11-30): the hint policy only orders the search, and there is no
clairvoyant search. The answer is seeded from its inputs (record, node, goal, horizon), so a
rerun gives the same answer. Validation: sampled play of the line tree agrees with its
number; on decks with no search cards it matches the odds page's exact numbers; brute force
on tiny decks. The fallbacks decided with the owner (2026-12-01, ticket 17): cards that
can't matter to the goal as one class (M6 19, exact). Estimates by sampling (M6 20) and the
split across workers (M6 16) left the crate in M6a 01.

In code (M6 05): `solver/src/solver/`, `odds(cards, record, node, goal, horizon)` →
`Answer` (`AlreadyTrue`, or `Odds`); WASM `odds`. It opens an engine session at the node of
the record projected to the turn player, then: at their commands the best of checking the
goal now (what attacking or ending the turn does) and every other legal command; at their
choices the best answer (every set of picks); at a chance the average over
`Chance::outcomes()`, a draw or the `Prizes` chance as one outcome per set of prints. An
opponent's choice during the turn, or an engine stop, is an error for now.

Speed-ups (M6 10): `odds_with(…, SpeedUps)` turns each on or off; `SpeedUps::NONE` is the
plain search, the reference every test compares against; `odds_within(…, max_positions)`
gives up with `TooBig`.
- **Copies collapse**: commands and picks are compared by **class** (`solver/key.rs`): a card
  in the hand or discard pile is its print and place; a Pokémon in play is its description
  (prints of its stack and attachments, damage, conditions, when it came into play and last
  evolved, whether it used its Ability this turn). Picks collapse only for cards in the hand,
  the discard pile or attached, which no step waiting in the effect names.
- **Order pruning** (sleep sets): benching Basics while the Bench has room for both,
  attaching Energy and evolving different Pokémon commute, when each is one action that
  leaves the player at their next command. After trying one, the others already tried sleep
  in its line. Anything else is treated as affecting everything. Benching commutes only with
  an Active in play: in the setup the first Basic becomes the Active (M6 20 fixed sleep sets
  there, which skipped lines with the other Basic Active).
- **Transposition table**, at the player's commands only (nothing waiting in an effect). The
  key holds the whole table by print (unordered places sorted), the history facts the rules
  read (each player's this-turn flags, Ability uses by print, each Pokémon's play turns,
  who has seen their deck), and before the first deck search what the player knew of their
  deck (`knowledge`). Only positions searched with nothing asleep are stored; a stored value
  may answer any position with that key (it is between the pruned and the true value, so the
  answer stays exact). It holds at most 2^17 entries, then starts again empty (M6 20: a
  worker's memory: a 60-card setup estimate grew 8 workers' tables to 7 GB).

Speed-ups II (M6 11), each with its reason in the code (`solver/key.rs`, `solver/reach.rs`):
- **Alike cards**: from the player's first deck search on, Items and Supporters with no card
  file are one class each, and in the horizon's turn, once a Supporter is played, every
  Supporter is one class (none can be played, nothing reads their names), unless the goal
  names them: in keys, commands, picks, and a draw's or Prizes chance's outcomes (searched
  once per set of classes). Not before the first deck search: what the player knows of their
  deck is kept per print then, so drawing one card or another changes it differently.
- **Early exit**: in the horizon's turn, a position from which a part of the goal can no
  longer hold is worth 0 without searching. In hand: too few copies left outside the
  prizes, or no card the player can still use that draws, searches a card of the group into
  the hand, or brings Pokémon into play from the deck. Other parts answer "possible" until
  they get a check of their own. A search into the hand that can find a Pokémon with an
  Ability counts as bringing (benched, Meowth ex finds a Supporter).
- **Inert cards** (M6 19, `solver/inert.rs`): in the horizon's turn, for a goal that reads
  only the hand, once nothing the player may still use can shuffle the hand into the deck
  (their Supporter played, or being played with no shuffle left), the cards the goal doesn't
  name that can only be moved (Energy, blank Items and Tools, Supporters, Pokémon with no
  Ability in a card file unless the decklist can put Pokémon into play or Rare Candy them)
  are one class per **search signature** (which of the decklist's search filters they
  pass), wherever they are out of play. Exact by the dominance argument below: some best
  line never plays one, and without those plays the engine reads them only by count and
  through search filters. A command that puts one into play still names its print. Never a
  Stadium, an Item with a card file, a Pokémon with an Ability, or a card the goal names.
- **Dominance pruning**: in the horizon's turn, for a goal that reads only the hand, while
  no card the player may still use can shuffle the hand into the deck, a command that only
  moves a card the goal doesn't name out of the hand with no effect of its own (a blank Item
  or Tool, a Basic or evolution without an Ability, an Energy) is skipped: leaving it out of
  any line ends with the same goal check. Benching a Basic stays in while a card of the
  decklist can take a Pokémon out of play (Run Away Draw): the Benched one may be promoted
  where one left in the hand loses the game.
- **Hints**: commands whose card can bring cards to the hand are tried first. Only the
  order: turning them off changes the time, never the odds.

Planned (owner grill, 2026-12-02; tickets M6 28 and 29):
- **Ceiling stop** (M6 28): in the horizon's turn, a position's **ceiling** is the chance
  that the goal can still be met at all given where its cards may be, worked out by the
  closed form. A decision stops trying commands once one reaches it, as it stops at 100%
  today. At node 26 of the Lucario sample ("Riolu"), the ceiling is the chance not all 3
  Riolu are prized (99.9%); Fighting Gong reaches it (it finds a Riolu whenever one is in
  the deck), so Lillie's Determination is never tried.
  - **Why it's exact.** Nothing moves a Prize card before the horizon turn's goal check (the
    goal is checked before the attack; no effect takes a card from the prizes), and the
    Energy cap below bounds every attachment the engine can make. So the ceiling is at least
    every line's odds, and a command that reaches it is a best command. Floating-point sums
    and the closed form may differ in the last bits: the stop allows 1e-12, and the answer
    is the best command's own value, within 1e-12 of the true one.
    It also needs the engine's draws to agree with the ceiling's split of the prizes: before
    the first deck search, once cards the player saw went back into the deck, the ceiling
    weighs each split by the engine's own weights (`docs/engine.md`, "Exact after seen cards
    go back in"; M6 31), so it stays on through Lillie's Determination and Run Away Draw.
    (M6 28 had no ceiling there while the engine's draws were a lower bound.) Only a card
    that moves prizes unseen (Redeemable Ticket, unsupported) would turn the ceiling off
    while it can be played, since nothing moving a Prize card is what makes the ceiling
    exact.
  - Only in the horizon's turn: in a turn before it, a Knock Out can take a Prize card.
  - **The pool**: the same unseen cards, prize count and split weights as the engine's
    chances, so the two agree. With nothing put into a deck since the setup, every split is
    alike and the pool comes from the state; otherwise from the knowledge walk (as the
    position's key). After the player's first deck search the prizes are known and the ceiling
    is 0 or 1.
  - **Each part** (a part with no ceiling of its own answers 1, so new parts plug in):
    - In hand: enough of the group outside the prizes (in the hand, the deck, or where an
      effect in the decklist can take it back from: discard pile, play).
    - In play: the same, counting copies already at the place; 0 when the place can't hold
      that many (more than 1 Active, more than the Bench limit).
    - Can attack: the Pokémon outside the prizes, and the Energy it's short of within the
      Energy cap, the Energy needed outside the prizes. The cost is the least it may be (M6b
      02): the printed cost less every attack cost reduction a card of the decklist or in play
      declares, as if all applied, or nothing when one declares a set; additions are left
      out.
    - Energy attached: the Energy short within the Energy cap, the Energy needed outside the
      prizes, and the Pokémon outside the prizes when none is in play.
    - And / Or: jointly, over how the goal's cards can split between the prizes and the
      rest: the chance each part (And) or some part (Or) can still be met. Never a product
      of the parts, which is wrong when they share cards.
    - A ceiling may ignore rules that only make it looser (a Stage 1 needs a Basic in play,
      switching into the Active Spot): a looser ceiling is still above every line, so it
      stays exact and only stops fewer searches.
  - **The Energy cap** (owner, 2026-12-02): the most Energy that can still be attached this
    turn: 1 if the turn's attachment is unused, plus, for each card of the decklist whose
    card file attaches Energy, the most it can attach times the copies that could still be
    used this turn (over-counting is fine). An effect with no fixed most removes the cap. An
    unsupported card is blank, so it attaches nothing in the engine either. Today no card
    file attaches Energy; an effect kind that does must give its most (the exhaustive match
    over effect kinds makes it say).
  - A ceiling of 0 is a sharper early exit for every part (today only In hand has one).
  - **Hints**: a search whose filter can find a goal card still in the deck is tried before
    a draw, so the command that reaches the ceiling tends to come first (only the order).
  - M7's "Your play vs. best play" searches the player's own command by itself: stopping at
    the ceiling (as at 100%) leaves other commands' values unknown.
- **Bound pruning** (M6 29, only if timings after 28 and 23 need it): where no command
  reaches the ceiling ("Solrock, Riolu": Fighting Gong finds one card, the other may need a
  draw), a command is dropped once it can't beat the best found so far.
  - **Why it's exact.** Every value is between 0 and 1. A chance step whose outcomes so far
    are worth `Σ pᵢvᵢ` (counted chance `Σ pᵢ`) is worth at most `Σ pᵢvᵢ + (1 − Σ pᵢ)` (or
    the outcomes' ceilings in place of 1). Once that is no more than the best command's
    value, the command can't be the best. A dropped command returns the lower bound
    `Σ pᵢvᵢ`, no more than its true value, as order pruning's low values already are.
  - Owner answers (grill, 2026-12-02): the bound reaches through every nested decision,
    choice and chance step (a decision's value is exact only when it ends above its target);
    values cut short are never stored in the transposition table (bound entries only if
    timings show positions searched again); on below sampled steps, with the samples'
    shares as weights; under a bound, outcomes with fewest outs first, then likeliest
    (only the order). Across workers: the combine step treats an unanswered subproblem as
    unknown between 0 and 1 and keeps one only while it could still change the best
    command, and the page reruns it after every answer.
  - How much it saves: Lillie's at node 26 misses about 0.7%; dropping it against a 99.9%
    command needs outcomes covering about a seventh of its misses, many outcomes today, one
    or two once 23 puts most misses in "No outs".

## Outs and goal-aware chance steps

Designed with the owner (grill, 2026-12-02; M6 21), after node 26 of the Lucario sample
("Riolu in hand", Lillie's Determination drawing 8) went past the cap: the draw had 12,799
outcomes by class, where the goal only cares about a handful, and the turn's commands before
Lillie's multiplied it. One solver stays (no separate "outs calculator": it would be a macro
move, miss lines such as Fighting Gong instead of Lillie's, and give a second answer that can
disagree with the line tree). The closed form becomes how a chance step is counted.

- **Outs**, worked out from the decklist's card files for the goal, never listed by the
  player. A card is an out when it is:
  - a card the goal names;
  - a **search** whose filter can find, still in the deck, a goal card or another out
    (Ultra Ball, Poké Pad for a Pokémon without a Rule Box, Fighting Gong for a Basic
    Fighting Pokémon; Meowth ex while a Supporter it can find is an out, so until the turn's
    Supporter is played; owner, 2026-12-02: one rule for every search, nothing hidden);
  - a **recovery** whose filter can find a goal card or an out in the discard pile, while one
    is there (Night Stretcher);
  - a **draw**: an Ability that draws (Lunar Cycle), a Supporter that draws while the turn's
    Supporter isn't played (Lillie's Determination, Iono, Judge), a Special Energy whose attach
    trigger draws (Enriching Energy; a search trigger, Telepathic Psychic Energy, is a search).
    Read by DSL word like the rest; an attach trigger is listed even after the turn's
    attachment, which only costs speed.
- **Needed by an out**: a card an out needs before it can be used keeps its own class without
  being an out (the Basic Fighting Energy Lunar Cycle discards; Solrock in play for it). A
  cost that reads only a count (Ultra Ball's two discards) needs nothing kept apart: the
  hand's size is kept.
- **Everything else counts only by how many**: one class, wherever it is out of play, for
  every card that can't change the goal or an out, including Stadiums, Tools and Items with
  card files once the analysis shows their effects can't touch the goal or its outs (M6 19's
  inert cards, widened by the outs). So "thin card A" and "thin card B" are one command:
  choosing which of n cards to play before a shuffle becomes how many, n + 1 options. The
  search still compares how many, never assumes "thin everything" (Ultra Ball needs discards,
  Lunar Cycle an Energy kept).
- **A chance step** is counted over those classes, each class's chance by the closed form
  (multivariate hypergeometric over the classes), with counts the goal can't tell apart
  capped: for "at least 1 Riolu", one or three Riolu drawn is the same outcome. A draw after
  which the goal already holds with nothing left in the effect is one outcome worth 100%:
  the player can end the turn there.
- **Exact only** (owner, 2026-12-02): a merge needs the same kind of argument as inert cards
  ("Why it's exact" in `solver/inert.rs`) and brute-force oracles in the tests. No "close
  enough" merges; estimates stay the fallback for what is still too big.
- **The result shows the outs**: "Outs: Riolu, Ultra Ball, Poké Pad, Fighting Gong", an
  unsupported card among them marked, so the player can spot a missing one.
- Built (M6 22): `outs(…)` → `Outs` (each `Out` with its print, kind and support, and the
  prints `needed` by an out; since M6a 14 outs of the kind `Requirement`) in
  `solver/src/solver/outs.rs`, and `GoalAnswer::Odds.outs`.
  An out needs a copy still in the deck as the player knew it. An Ability counts as usable
  once its Pokémon is benched, so Lunatone is an out by its card. Searches finding outs are a
  least fixpoint, so a search never counts by finding its own copies. Every out is listed,
  even one a card in hand already makes redundant (owner, 2026-12-02). Listing a card that
  can't help in some line only costs ticket 23 speed, never exactness.
- Built so far (M6 23, `SpeedUps::out_classes`, `solver/inert.rs`): only search and discard
  filters a card the player may still use this turn carries split inert classes (Meowth ex's
  Supporter filter dies once it's benched); Items whose effects only switch an Active or give
  a Special Condition, and Stadiums (no Stadium effects in the engine yet), are inert for a
  hand goal while nothing takes cards back from the discard pile. That list becomes a rule
  (M6 33, "Harmless" below). Hints try the answers to a
  search that take the goal's cards first (a discard keeps them), and a card that can search
  a goal card before a draw.
- **Capped chance groups** (owner and Claude, 2026-12-02; how "counts capped" and "a draw
  after which the goal holds" are made exact): group a chance's outcomes by the capped counts
  the goal and its outs can tell apart, each group's chance from the closed form, and search
  one representative per group. Its value is the group's when the ceiling is 0 there (every
  member has the same capped goal counts), or when it reaches the goal for sure by a line
  that reads only grouped cards (legal and ending the same in every member); otherwise the
  group splits into its members. Node 26's Fighting Gong `Prizes` chance: 65,885 outcomes
  today, 2 groups (a Riolu left in the deck: 100%; all 3 prized: ceiling 0). Ticket 23 has
  the details and the first session's pitfalls.
  Built for the player's `Prizes` chance (M6 23, `SpeedUps::capped_groups`,
  `solver/src/solver/groups.rs`): the key is each tracked print's copies left in the deck,
  capped (the goal's prints at its highest count, outs and what they need at 1); the ceiling
  test uses only the ceiling's prize part, since mid-effect the card being played is in no
  zone its reach check reads; a sure line is accepted with no chance step or opponent's choice
  in it and its deck picks only of tracked prints within the group's counts; the step is
  summed outcome by outcome, as without groups.
  Built for the player's draws (M6 23 1a, `groups.rs`, "Draws"): **line reuse**, each
  outcome trying the sure lines found at earlier outcomes through the engine's own checks,
  worth exactly 1 when one goes through, else searched. Every outcome is still walked; the
  owner grill of 2026-12-03 replaces the planned next steps (a later draw grouped alike,
  discards by count) with sure-out groups built from counts, with line reuse as their
  fallback.
- **Thinning grouped by count** (owner grill, 2026-12-02): one class for every non-out
  whatever searches can take is not exact. Taking a goal card isn't always better than taking
  a non-out: with Ultra Ball, Fighting Gong and Lunar Cycle for "Riolu and Lillie's", Ultra
  Ball on a Mega Lucario ex and Fighting Gong on Riolu thin two cards before the draw. No
  setting turns thinning off (replaced 2026-12-09 by the thinning option, built in M6b 40,
  "The thinning option" under "One model"): every thinning line stays, and non-outs are grouped by what
  thinning reads, "how many can still leave the deck", each grouping with its written
  argument (as `inert.rs`) and on/off tests:
  1. **By zone**: a search reads only the deck, a discard cost only the hand, a recovery only
     the discard pile. Once nothing can shuffle the hand back, an inert card's class in the
     hand holds only the discard filters it passes, in the deck only the search filters, in
     the discard pile only the recovery filters.
  2. **Capped by the searches left**: each search takes one card, so the deck's non-outs
     count as how many there are (what a draw sees) and, per search filter, how many it could
     take, capped at the uses of that search still possible this turn. Bites hardest after
     the turn's last draw, when search cards left in the deck can't be reached.
  With them: a draw after which the goal holds, with nothing left in the effect, is one
  outcome worth 100%; a search card that no live draw or search can bring to the hand stops
  carrying a live filter. After capped chance groups: build 1, measure node 44, then 2,
  and report; if they don't reach
  about 10 s, next is bound pruning (ticket 29), never an inexact merge.
  The line rules' draw groups do 2 as built (#81, "One model", "Exactness", "Coarser keys",
  thinnable cards): the harmless cards each set of searches still usable can take are one
  class, its count kept apart only below what the turn's searches and draws can still use;
  enough left counts with the harmless cards, and after the turn's last draw nothing does.
- **Thinning** before a shuffle: its commands are the search's, by class, with one pruning
  rule since the owner grill of 2026-12-03 ("Thin before the shuffle", below). How much a
  thinning choice was worth (Lillie's right away 84%, after thinning 87% at node 26) is shown
  by M7, "Your play vs. best play".
- Acceptance (owner, 2026-12-02): on the Lucario sample, node 26 "Riolu" and node 44
  "Solrock, Riolu" come out exact, no "About", within the budget (about 10 s), equal to the
  plain search and brute force on the oracle decks.

### Sure-out groups and the rules before a draw (owner grill, 2026-12-03)

Why: the owner worked node 44 ("Solrock and Riolu in hand", this turn; Team Rocket's Petrel
has no card file, so not usable) by hand in a few steps, while the search walks every order
of play before Lillie's Determination and then every hand Lillie's can draw (6,329 after
merging, for each slightly different deck the turn reaches), and didn't finish in 20M
positions. A player reasons with a few rules: which plays before the draw can't be worse,
and what the draw needs to give. These are those rules, each exact with its argument. They
are what keeps the solver's work feasible on a turn with a big draw; build them in this order.

The owner's line at node 44, as the example throughout: bench Meowth ex and take Lillie's
Determination (not Judge: it draws more); play Ultra Ball discarding non-outs (which two of
Mega Lucario ex, Boss's Orders, Hariyama doesn't matter); play Premium Power Pro and bench
Lunatone (thinning before the shuffle); play Lillie's Determination, then count the chance
the 8 cards cover what's missing.

1. **A second copy of an Ability isn't an out.** A Pokémon counts as an out for its Ability
   only when no copy already in play gives that Ability, for an Ability that can be used
   once a turn by name ("You can't use more than 1 Lunar Cycle Ability each turn"). At node
   44 a Lunatone is on the Bench, so the Lunatone in hand isn't an out (owner): a second one
   can't use Lunar Cycle again. It then counts as a harmless card for rule 2. Exact: outs
   only decide classes and keys, and this card can't change the goal by its Ability.

2. **Thin before the shuffle.** In the horizon's turn, for a goal that reads only the hand by
   "at least" counts: while a harmless play is left of a card that is neither an out nor a
   card the goal names (a blank Item such as Premium Power Pro without a card file, benching
   a Pokémon that can't help, by rule 1 the second Lunatone), the command that plays a
   Supporter whose effect is "shuffle your hand into your deck, then draw n" is skipped. The
   line that makes the harmless play first, then plays the Supporter, is at least as good.
   - Why it's exact: compare the two lines at the Supporter. Without the harmless play, the
     card x goes into the deck, and the draw is from a deck one card bigger. Couple the two
     draws: draw from the bigger deck; whenever x comes up, draw the next card in its place
     instead. The hand then holds some card y where it would have held x, and is otherwise
     the same. Everything x could do in that hand, y can do too: x is harmless, so its only
     uses are being discarded for a cost (any card counts) or played to no effect, and a
     card kept in the hand never lowers an "at least" goal. So every hand without the play
     is matched by a hand with it worth at least as much, with the same chance.
   - **Harmless** (owner, 2026-12-03), by what a card can do, not a list: none of its
     effects can move a card between zones (draw, search, discard, shuffle the hand or a
     Pokémon into the deck, put a card into play, take one back from the discard pile).
     Effects on damage, switching an Active, Special Conditions and a deck shuffle alone
     are harmless; a new kind of effect isn't until it is classified. So Premium Power Pro
     stays harmless when it gets a card file. Inert cards use the same rule.
   - No **Stadium** is a harmless play. The blank-Stadium rule (owner, 2026-12-04: Gravity
     Mountain, no card file, before Lillie's while every Stadium of the decklist and the one
     in play has none) is gone (#119; owner, 2026-12-10: "it sounds very niche"). A Stadium
     with a card file waits for its effect to be classified, as before (Gravity Mountain's
     −30 HP: harmless only while it Knocks Out no Stage 2, since a Knock Out takes a Prize).
   - The line rules play no unsupported card as a thin (#119, `Thin::thin_play`, `thin::known`):
     an Item, a Tool or a Basic with no card file (unless `cards.json` gives all it does: a
     vanilla Basic, a Basic Energy; or it is a Basic whose only unsupported parts are attacks,
     #118) goes back into the deck with the hand. The reference
     search, which tries every line, still holds the Supporter back for one (treated as blank,
     the coupling holds), so its answer can be above the line rules' there. The small board
     that tests the played thin, "Damage Items before Lillie's", holds supported harmless
     Items for that reason (#126: it held Blank Items until then), and the line rules give
     its kept odds.
   - A **Tool** whose card file changes only costs (Air Balloon, M6b 02) is a harmless play
     for the reference search's coupling while nothing in the decklist takes a card back
     from the discard pile or from play (`Thin::plays_to_no_effect`): attacks aren't made
     before the goal is checked, and a cheaper retreat only changes the Active and which
     Energy go from play to the discard pile, where they stay. The reference's sure-out
     groups count such a Tool or Stadium with the harmless cards. The line rules judge a
     Tool or Stadium by what it does on the board and read recovery from the outs not spent
     (#127, rule 3).
   - Holds only while nothing the player may still use this turn reads the hand's or the
     deck's size (a "draw until you have n cards", a deck-size count); none is in the
     decklists today, and a test card that reads it keeps the rule off.
   - It doesn't contradict "never assume thin everything" (above): that is about choices
     earlier in the turn (keeping two cards for Ultra Ball, an Energy for Lunar Cycle). This
     rule fires only at the moment the Supporter would be played, when every card left in the
     hand is about to go into the deck anyway.
   - Outs are never forced. **Ultra Ball before Lillie's** is still compared with keeping it:
     played, it thins three cards (itself and two discards), and the card it finds goes back
     into the deck with the hand (Lillie's shuffles the hand in; owner, 2026-12-03), so its
     target doesn't matter unless that card is played first; kept, it goes into the deck as a
     sure out for the draw. The counts decide, and with rule 4 each version of the draw is
     cheap to value.

3. **More draws dominate.** Between two Supporters of the same shape, "shuffle your hand into
   your deck, then draw n" with n worked out at that moment (Lillie's Determination 6, or 8
   with 6 Prize cards left; Judge 4, where the opponent also shuffles and draws 4, which a
   passive opponent's hand never feels), the one with the larger n dominates for a hand goal:
   the smaller draw is the first n cards of the larger one, and extra cards never lower an
   "at least" goal (with rule 2's hand- and deck-size condition). Used both when choosing
   which to play from the hand and when a search picks one: Meowth ex takes Lillie's over
   Judge (the one left behind is a dead card in the deck either way once the turn's
   Supporter is played). Iono is a different shape (the hand goes to the bottom of the deck,
   where it can't be drawn) and stays out. Dormant until Judge has a card file.

   Built (M6 33): rule 1 in `outs.rs` (`SpeedUps::ability_copies`; the result's outs always),
   for an activated Ability limited by name, while nothing evolves the copy in play and its
   own effects can't take it out of play. Rules 2 and 3 in `solver/thin.rs`
   (`SpeedUps::thin_before_shuffle`, `SpeedUps::more_draws`), off for the whole decklist when
   a card in it reads the hand's or deck's size. "Harmless" is `inert::harmless_effect`, also
   used by inert cards. What the coupling needed beyond the steps above:
   - a harmless card passes no discard filter of the decklist that isn't "any card" (else it
     is needed by Lunar Cycle and its kin), and puts nothing into play that an effect reads
     there (Solrock);
   - **Bench room**: benching a Pokémon is a harmless play only while the Bench keeps room
     for every Pokémon a later play could want there (each Basic of the decklist outside play
     with an Ability, one per name for an Ability limited by name and none when one in play
     gives it, one of each name an effect reads in play while none is); a full Bench would
     tell the two lines apart;
   - a search that would take x from the deck only trades the search card for a card that
     counts, so keeping the search card does as much;
   - a harmless play put to sleep by order pruning doesn't hold the Supporter back (only
     positions with nothing asleep go into the transposition table).
   Found on the way (a new small board, "Meowth ex picks Lillie's or Draw 4"): early exit and
   the ceiling missed that a search can find a card that draws (Meowth ex finding Lillie's),
   and gave 0 for 0.945; `reach.rs` now counts a search into the hand that can find an Item or
   a still-playable Supporter that draws or searches.
   Owner review (2026-12-03): with rule 1 the Lunatone in the deck stops being an out, so
   "needed" now also counts what an Ability in play still to use this turn needs (the
   Lunatone on the Bench needs a Basic Fighting Energy for Lunar Cycle after Lillie's), and
   never a name already in play (Solrock).

4. **Sure-out groups: value a draw from counts.** A **sure out** (`GLOSSARY.md`) is a drawn
   card that by itself gets one of the goal's cards into the hand for sure: the goal card, or
   a search that can find one while a copy is still in the deck. At node 44 Riolu and Solrock
   are both Basic Fighting Pokémon without a Rule Box, so Poké Pad, Fighting Gong and Ultra
   Ball can each find either: the searches are interchangeable.
   - **The groups**, built from count vectors, never by listing hands: whether each goal card
     is drawn, and how many interchangeable searches are drawn, capped at what is still
     missing. After Lillie's the whole hand is new, so both Riolu and Solrock are missing:
     a group is covered (worth 1) when the goal cards drawn plus the searches drawn cover
     both, with a copy of each card a search takes still in the deck. Riolu or Solrock drawn
     needs one search; neither needs two.
   - **The chance** of each group is the multivariate hypergeometric over those counts and
     "everything else", from the deck as the player knew it.
   - **Ultra Ball's cost by count.** Ultra Ball needs two other cards discarded. A hand of n
     drawn cards that uses u Ultra Balls keeps the goal cards it holds and the searches it
     plays, so it has room when n − (goal cards kept) − (searches played) ≥ 2u. With 8 or 6
     drawn that always holds for one Ultra Ball; it fails only near an empty deck (owner's
     example: 3 cards left, Lillie's draws those 3, one is the goal card, one Ultra Ball, one
     card left to discard). Where it fails, Ultra Ball isn't a sure out in that group. One
     check per group, never per hand; which cards are discarded doesn't matter (any spare
     card).
   - **Searches that aren't interchangeable** (a goal of Riolu and a Basic Fighting Energy,
     where Poké Pad finds only Riolu): counts per goal card, and a group is covered when
     searches can be matched to the missing cards.
   - **Why a group's value is exact**: one example hand is searched per group, and its value
     is the group's by a written argument extending the `Prizes` groups' ("Capped chance
     groups", `groups.rs`): its line uses only goal cards and sure outs within the group's
     counts, deck picks of goal cards within the copies left, and discards by count as above,
     the same in every hand of the group. A group whose example line breaks the argument
     falls back to its hands, each checked by line reuse or searched.
   - **Groups not covered** are valued by searching their example, and their value can be
     strictly between 0 and 1 (rule 5).

5. **A later draw grouped the same way.** In a group that isn't covered, what can still help
   may be another draw: at node 44, Lunar Cycle (Lunatone on the Bench, Solrock in play, a
   Basic Fighting Energy discarded) draws 3, valued like Lillie's by the sure outs it gives
   against what is still missing. Its chance depends on the deck it draws from, which depends
   on which sure outs the first draw took, so these groups are keyed by exact counts of each
   sure-out kind drawn (not capped) and by what the later draw needs to happen at all (the
   Basic Fighting Energy in hand; a hand without it can't use Lunar Cycle). At node 44 that
   is about 4 to 8 groups (owner and Claude, 2026-12-03):
   - Lillie's drew a Riolu: Solrock is missing; Lunar Cycle's outs are the Solrocks left and
     every search (a Riolu left doesn't help);
   - Lillie's drew a Solrock: the mirror, with different counts (one Solrock is in play, and
     the prizes hold different cards);
   - Lillie's drew one search and no goal card: it takes one card; the outs left are both
     goal cards and the other searches;
   - Lillie's drew nothing useful: Lunar Cycle's 3 cards need two sure outs;
   each with the Energy in hand or not (no Energy: 0). Not one search in total and not one
   per hand. With no Solrock in play the goal never benches its own Solrock to use Lunar
   Cycle: keeping it in hand already meets that part (owner). Replaces ticket 23's item 1b.

Line reuse stays as the fallback in rules 4 and 5. "Search a goal card rather than an out"
was dropped (owner, 2026-12-03): it matters only for a goal read as "each card in hand at
some point", not today's "all in hand at once". Tests for each rule: on/off against the
plain search on small boards, a hand-computed hypergeometric value for rule 4, a "looks
safe but isn't" case per rule (Ultra Ball near an empty deck; a test card that reads hand
size keeping rule 2 off; a test-only draw-4 Supporter for rule 3 until Judge has a card
file); the whole crate with the 812 kept comparisons. Node 44's timing isn't a criterion (owner,
2026-12-03): after step 5 the owner reviews a printed table of its Lillie's draw and Lunar
Cycle groups as the solver counts them (chance, value, how valued). Tickets: M6 33 (steps
1 to 3), M6 34 (steps 4 and 5).

## Split and estimates (removed)

The split of one search across workers (M6 16) and the estimates by sampling big chance steps
(M6 20: "About 62% (±2)") were built for the expectimax and left the site and the crate in
M6a 01 (owner, 2026-12-03; [ADR 0004](adr/0004-line-rules-not-exhaustive-search.md)): the
line rules' chances are exact, so there are no estimates, and one goal is one search in one
worker. The history is in git history (M6 16, 20).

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
- **Shuffles fixed in advance** (sampled validation): the nth shuffle of a game applies a
  permutation drawn from (game seed, n) to the pile in a canonical card order. Then a line
  can't get a different shuffle by playing its cards in another order. Coin flip k is
  likewise drawn from (game seed, k).
- Early exit: a sampled game whose prizes (or remaining deck) already make the goal
  impossible isn't searched.
- Oracles share no code with the solver: brute-force enumeration on tiny decks (about 14
  cards), the closed form, and seeded Monte Carlo.
- **Testing a speed-up** (M6 35). The plain search is the reference, but it runs only when
  a kept list is rewritten (after an engine or card-file change, and at a milestone's end):
  the wide run's 812 real-node comparisons (`solver/tests/fixtures/speed-ups-reference.json`,
  rerun by game: `GAME=a,b`; each game's card files fingerprinted in
  `speed-ups-reference-cards.json`, so a game whose card files changed since its run is
  **stale**, skipped by the tests on the kept odds and named by `print_the_stale_games`;
  rerun by hand only, since a shared card makes many games stale at once (owner,
  2026-12-04); an engine change still needs the whole run)
  and the small boards' (`solver/src/solver/tests/small_boards.rs`, kept in
  `small-boards-reference.json`: Lillie's and searches before a draw, Ultra Ball, Lunar
  Cycle, harmless Items before Lillie's, a `Prizes` chance, the test-only kit; about 2 minutes to
  rewrite). Both are checked in seconds with every speed-up and with each left out, and the
  tiny deck with each alone, all taken from `SpeedUps`' own fields (`each_alone`,
  `each_left_out`), so a new flag is covered the moment it exists. A rule's test is
  `rule_test(board, goal, without)`: the kept odds with and without it, fewer positions with
  it. The test-only kit (`cards/test_only/`: a hand-size reader, a draw-4 Supporter, a
  damage-only Item, an unclassified effect, and since M6a 03 an Item searching up to 2 Pokémon
  into the hand) is for each rule's "looks safe but isn't" test.
