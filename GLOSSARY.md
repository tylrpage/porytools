# porytools

The shared language for porytools, the Pokémon TCG deck-analysis tools. Code, specs, UI text
and conversations use these words. Game terms follow the official rules and PTCG Live wording;
this file covers the words porytools adds on top.

## Game records

**Game record**:
A whole game (or a solver's tree of games) from the two decks onward, as a start plus a tree
of actions. The format is in `docs/game-format.md`.
_Avoid_: replay file, log, save

**Action**:
One main entry in a record: something a player did, or a rule step, with the changes it made.
_Avoid_: event, move, step

**Change**:
One alteration to the state inside an action, such as a card moving between zones or a
reveal. Changes are the only thing that alters the state.
_Avoid_: sub-event, effect

**Node**:
One action's place in a record's tree. The state at a node is everything from the start up to
and including it.

**Main line**:
The path through a record that follows each node's first child.

**Branch**:
A path that leaves the main line at a node: a different decision, or a different draw.
_Avoid_: variation, fork

**Log**:
A record's actions as a list, one entry per action, grouped by turn, as the replay viewer
shows them beside or over the board.
_Avoid_: event log, battle log, history

**Viewpoint**:
Whose knowledge a record holds: one player's, or `all` (everything, as solver output has).
The replay viewer's Viewpoint menu shows an all-seeing record as one player saw it, or as
**Both players** (every fact either player knew, never more). The replay view never shows a
record's full truth.
_Avoid_: perspective, POV

**Projection**:
A record reduced to one player's viewpoint: whatever that player didn't see becomes unknown.

**Instance**:
A single card that can still be told apart from its copies, because it's known where it went.
A shuffle into the deck ends it.

**Bottom group**:
Known bottom cards of a deck whose order among themselves no one knows, such as a hand
shuffled and put on the bottom (Special Red Card). A draw that reaches it takes any of them.
A card put on the bottom on its own is a group of 1.

**Inferred**:
A flag on an action or change the source never stated, but the rules or a known card effect
imply.

**Query**:
A fact worked out from the table and its history rather than stored, such as "played a
Supporter this turn".
_Avoid_: flag, status (for these)

**Turn number**:
The game's single count of turns: 1 is the first player's first turn, 2 the second player's
first, and 0 is setup. Never shown to users.

**Your turn N**:
How the UI counts turns: the player's own count, as players say it.
_Avoid_: showing the turn number

## Live import

**Live log**:
The text log of a game that PTCG Live gives a player, from setup to the end of the game.
_Avoid_: battle log, game log (in our own text: say "PTCG Live log" in the UI)

**Import**:
Turning a Live log and the player's decklist into a game record.
_Avoid_: conversion, parse (in UI text)

**Guess**:
A point in an import where the Live log allows more than one table (which copy, which print),
and nothing in the rest of the log rules all but one out.

**Question**:
A guess as the import asks it: one prompt, its options, and the Live log line it comes from.
_Avoid_: settling question, prompt (for the whole thing)

**Clue**:
Something in a Live log that rules out options of a guess for certain, such as a damage
breakdown naming a Tool, or too little damage for a Knock Out.
_Avoid_: hint

**Settle**:
To pick one of a guess's options. An import isn't finished until every guess is settled.

**Session**:
What the replay page has open: an import in progress or a finished record. Saved in the
browser and reopened automatically; "Start over" begins a new one.

## Engine

**Engine**:
The rules of the game as code: which commands are legal in a position, and what they do.
_Avoid_: simulator, rules checker

**Command**:
What a player asks the engine to do: play a card, attach an Energy, evolve, retreat, use an
Ability, attack, end the turn. One command becomes one or more actions in the record.
_Avoid_: move, option

**Choice**:
What the engine asks a player for partway through a command: which cards, which Pokémon, how
many, in what order, or whether to use a "may".
_Avoid_: prompt, decision

**Chance**:
A step whose outcome is random: a draw, a coin flip, a prize taken, a look at the top of the
deck.

**Triggered effect**:
An effect that fires by itself on what just happened ("when you play this Pokémon from your
hand onto your Bench", "when this Pokémon is Knocked Out"), not by a command. A "may" in it
is a choice as it fires; several at once give their controller a choice of order. An
**attach trigger** is a Special Energy's "when you attach this card from your hand", fired
only by the turn's attachment and run inside it.
_Avoid_: passive, auto-ability

**Called**:
A chance outcome chosen by whoever drives the engine (a line tree's branch, a card test)
instead of left to luck. Internal only: the UI never uses the word; a line tree shows "if you
draw Rare Candy (34%)".
_Avoid_: forced, rigged

**Modifier**:
A continuous effect that changes, sets or ignores one value (damage, a cost, HP, a turn
limit…). Worked out each time, never stored.
_Avoid_: buff, status effect

**Attack rules**:
An attack's own text about its damage rules: "If …, this attack does nothing", "isn't
affected by Weakness or Resistance", "isn't affected by any effects on your opponent's Active
Pokémon". Part of the attack's script, not a continuous effect.
_Avoid_: attack modifier (a modifier is a continuous effect)

**Continuous effect**:
An effect that holds while its source is there (a Tool or Special Energy attached, an
Ability of a Pokémon in play, the Stadium in play): a modifier or a restriction, applied to
the Pokémon or players it names.
_Avoid_: static effect, aura, passive

**Restriction**:
A continuous or lasting effect that makes a command illegal ("has no Abilities", "can't play
ACE SPEC cards", "can't retreat"). Changes no value, unlike a modifier.
_Avoid_: lock (alone), block, ban

**Ability removal**:
A restriction that takes Abilities away ("has no Abilities", Damp's "lose any Ability that
requires the Pokémon to Knock Out itself"). Worked out before any other effect: a remover
works unless a remover that works removes it; removers that would remove each other are
`Unsupported`.
_Avoid_: ability lock, nullify, negate

**Lockout**:
A lasting restriction from an attack on a Pokémon or player for a later turn ("during your
next turn, this Pokémon can't use Mega Brave", "can't attack during your opponent's next
turn"). On a Pokémon it ends when that Pokémon moves to the Bench, evolves or devolves.
_Avoid_: cooldown, attack lock

**Provides**:
What an attached Energy card counts as for costs: one or more units, each paying a symbol of
the types it allows (Basic Fighting Energy provides one Fighting; Mist Energy one Colorless).
Worked out each time, from the card and what it's attached to.
_Avoid_: gives, counts as, energy value

**Limit**:
How many times something may happen in a turn, or how many fit (one Supporter, a Bench of
5). A query that modifiers can change.

**Pokémon Checkup**:
The rulebook's step between turns, after the turn's end: Special Conditions take effect in
a fixed order (Poisoned, Burned, Asleep, Paralyzed), then any "during Pokémon Checkup"
effects. One `checkup` action in a record, written only when it does something.
_Avoid_: between-turns step, upkeep

**Check ladder**:
The rulebook's checks after each complete action and after Pokémon Checkup, rerun until
nothing fires: "before Knock Out" effects, Knock Outs, Prize cards taken, win or lose,
limits, promoting a new Active. Never in the middle of an action.
_Avoid_: state-based actions, cleanup

**Engine session**:
The engine's working state at one node of a record: the fold's state, the steps still to
run, and what it waits for (a choice, a chance, or a player's command). Never part of the
record.
_Avoid_: session (alone: that's the replay page's)

**Pending**:
Where cards in the middle of an effect sit in the engine session (looked at, revealed,
about to be chosen) until the effect puts them somewhere.
_Avoid_: limbo

**Unseen cards**:
A player's cards they can't name where they are: their decklist less every card of theirs
they've seen, in any zone. Their deck and their unknown prizes are among them. A search with
unknown prizes asks which unseen cards are prized (a chance).
_Avoid_: remaining cards, outs (for these)

**Cheat**:
A change to the table outside the rules, from the cheats toolbox: add damage counters, put a
card in a hand, name an unknown card. Odds after a cheat carry an asterisk.
_Avoid_: edit, adjustment

**Analysis**:
What the replay view shows of a node beyond the public board: what can be inferred (unseen
cards, known deck top and bottom, the opponent's known cards) and the odds and lines toward a
goal from that node. Its purpose is to show everything the player could have known at that
moment.
_Avoid_: Explore, what-if, sandbox (playing on freely is not a feature)

**Study**:
A shareable bundle: a record, the goals set at its nodes (each with its horizon) and notes. It
holds no results: whoever opens it reruns them. Shared as a copy-and-paste code.
_Avoid_: review, analysis, annotation (for the bundle)

**Note**:
A player's plain text on a main-line node or a goal in a Study, never in the record.

**Horizon**:
When a goal must hold by: **This turn** or **Next turn** (the end of it goes without saying;
next turn plays a passive opponent's turn in between); from node 0, by your turn 1 or 2,
going first or second.
_Avoid_: deadline, depth

## Replay knowledge

**Not seen yet**:
A player's own cards that could still be prizes: in their deck or their prizes, they can't
tell which. Shown in both their deck and prize views until their first deck search, never
after it.
_Avoid_: unknown cards, remaining

**Known in your deck**:
Cards that must be in the player's deck and can't be prizes (shuffled back from their hand,
the rest of a Ruler's Roar). From their first deck search, the whole deck (a whole-deck
search returns its known top and bottom cards to it), plus any prizes
the record never names (a Live log that doesn't show them, the prize question skipped):
the player saw them, the record can't say which they are, so like the solver the deck
list counts them in the deck, with a line saying how many.
_Avoid_: In your deck or prizes (the old split around unnamed prizes)

**In their deck or hand**:
The opponent's cards that went into their deck or hand while the player knew them, less one
per copy of that card seen coming out. A rough picture of their known resources, not
cleared by their draws.

**Seen this game**:
Per card, the most copies of the opponent's known at one moment. A certain lower
bound, shown as a plain number.

## Solver

**Goal**:
What the user wants the deck to reach, written in the goal language (Pokémon in play, attack
payable, a card played or an Ability used this turn, combined with and/or) with a horizon, and checked at the end of the horizon's turn
(when the player would attack or end it). In a Study each goal is set at a node and reruns
when opened.
_Avoid_: target, condition, win condition, question (that's the import's)

**Out**:
A card or Ability worth having this turn, wherever it is (deck, hand or in play): a card a way
needs (Switch, Riolu for "Riolu in hand"), a card or Ability that can bring one or another out
(a search, a draw, a card back from the discard pile), or a card that meets an out's unmet
requirement (the Basic Fighting Energy Lunar Cycle discards). Worked out from the decklist's
card files, never listed by the player; a result shows the goal's outs.
_Avoid_: key card, answer, needed card, goal card (say "a card a way needs")

**Piece**:
A fact a goal, or a way, needs to be true: cards passing a filter in a place (the hand, in
play, the Active Spot, attached to a Pokémon, the discard pile) and how many, or a fact of the
turn ("Lunar Cycle not used this turn", "the retreat not used", "a Bench spot free"). A goal
part only says which pieces it needs ([ADR 0008](docs/adr/0008-goal-parts-declare-pieces.md));
the goal builder offers some kinds of piece, the map has more. A piece of the goal with no way
left makes the goal 0% this turn. ([ADR 0010](docs/adr/0010-the-map-of-ways.md), M6c, being
built: until then the code's pieces are the goal's only, and a way's are its requirements.)
_Avoid_: step, component, prerequisite, requirement (a way needs pieces)

**Wanted Pokémon**:
One Pokémon a goal asks for, with what it asks of it: which cards can be it, where (in play,
Active, Bench), the Energy it must have, nothing stopping its attack. Parts of one `and` that
name the same Pokémon to attack or hold Energy are about one wanted Pokémon; "2 Dreepy in
play" is two. Internal only: the page never uses the word.
_Avoid_: slot, target, subject

**Way**:
One effect of a card file, or one action of the game (bench, evolve, the turn's attachment,
the retreat), that makes a piece true, whatever it comes from. A way **needs** pieces, narrowed
by the piece it serves (Night Stretcher, as a way to "Basic Fighting Energy in the hand", needs
"Basic Fighting Energy in the discard pile"), and **moves** cards from one place to another.
Two ways conflict when one moves away what the other needs. A way is alive (its pieces hold),
unmet (one doesn't, but has a way) or dead (one has no way left); **dead for the turn** when
that piece can never hold again this turn. A drawing effect is one way to every piece that
wants a card in the hand. A way with no draw between it and the goal is **certain**.
_Avoid_: route, path (a sequence of play is a line), option (that's the line tree's)

**Map** (of ways):
The graph the solver plans on, built for one analysis question (a goal at a position): one
node per piece, one per way (an effect and the piece it serves), and a **lookup** from each
card and Ability to the pieces it meets and the ways it is. Everything that asks "what can
still get me there" reads it: the lines proposed, what the draw groups keep apart, the outs,
"no way", what a play costs. It holds what each effect's own text asks for and does; whether a
play is valid, and what a cost comes to, is the engine's
([ADR 0009](docs/adr/0009-solver-pillars.md), [ADR 0010](docs/adr/0010-the-map-of-ways.md)).
_Avoid_: graph (in UI text), plan, tree (the line tree is another thing)

**Catalogue**:
What each effect of a decklist's cards needs and moves, read from the card files once per
decklist by DSL word, with the actions of the game entered as effects. The map is the
catalogue matched against a goal's pieces.
_Avoid_: index, effect list

**Free, costly, never** (of a play):
What the map says of a play, from the map after it. **Free**: every way alive before is still
alive; made at once. **Costly**: a way died or lost a piece, but every piece of the goal still
has a way; valued made and not made. **Never**: a piece of the goal has no way; not proposed.
_Avoid_: safe, risky, bad

**Range**, **floor**, **ceiling**:
The answer of an analysis: the floor is the best odds over what the solver explored, never
above the truth; the ceiling is never below it; they meet when everything was explored. The
solver works on whatever could still move the answer most and stops when the range is narrow
enough or at the budget ([ADR 0011](docs/adr/0011-the-odds-are-a-range.md)). Never sampled.
A draw group not valued yet is **open**: the floor counts it for nothing, the ceiling for the
most it could give. The **width** is how narrow the range must be to stop (1 percentage point
to start). The ceiling is above every line the map holds; a missed line can be above it.
_Avoid_: estimate, About, confidence interval, margin of error

**Not answered yet**:
A goal the line rules can't answer so far; the page shows "Not available yet".
_Avoid_: not covered

**Spent**:
Of an out: it can't be used again this turn (its Ability used, the turn's Supporter played,
no copy left that could still reach play); its requirements stop making outs. Never undone
later in the turn.
_Avoid_: used up, exhausted

**Covered**:
Of a requirement: the hand already holds enough to meet it for every use left this turn.
Unlike spent, a later shuffle of the hand can undo it.
_Avoid_: satisfied, met (for every use left)

**Sure out**:
A drawn card that by itself gets one of the goal's cards into the hand for sure: the goal card
itself, or a search that can find one while a copy is still in the deck (Ultra Ball only when
the hand has enough other cards to pay its cost). A draw's groups count the sure outs it
gives against the goal cards still missing.
_Avoid_: guaranteed out, hit

**Line rule**:
A rule that proposes plays toward a goal the way a player thinks of them, by what cards do,
never by their names: "search for what's missing", "thin before the shuffle". The solver
tries only the lines its line rules propose. A **getting rule** gets the cards the ways left
need into the hand (search the deck or the discard pile, draw, thin), the same for every goal;
a **board rule** uses them for one piece (bench, evolve, attach, retreat, switch).
_Avoid_: heuristic, macro move, strategy

**Draw group**:
The outcomes of a chance step (a draw, or which cards are prized) that the line rules can't
tell apart, valued once, with one chance from the closed form. Named by its outs: "Riolu and
a search", "No outs", by its thinnable cards when the draw kept them apart ("No outs,
Hariyama drawn"), and by its thinning cards when its line thins ("Basic Fighting Energy,
1 thinning card"). The line tree shows groups with the same name and odds as one entry.
On the map (M6c), a draw's groups are **keyed by the lookup**: two hands whose cards hit the
same nodes are one group, a card the lookup doesn't know only counts, and only a way dead for
the turn stops its cards being kept apart.
_Avoid_: bucket, class (that was the old search's word), outcome group

**The rest**:
At a draw, every card that is no card the ways left need, no out not spent, no requirement
card of one, and that no line rule can play or read this turn. Draw groups count the rest as
one number, whatever a card's own effect. A card of the rest is **harmless** when it may also
be played as thinning before a shuffle (its play changes nothing). Decided in the speed-up
session (#60), built in M6b 39; the reference search's draws still count only harmless cards
together.
_Avoid_: junk, dead cards, non-outs (an out that is spent is in the rest too)

**Harmless stack**:
For a draw inside earlier draws' groups, the cards each of those draws counted together as
harmless, outermost first. Each later draw must count each entry's cards all together, or a
group's value wouldn't be exact (`NotExact`). Reports carry it for each draw and for an error.
_Avoid_: harmless list, inert stack

**Solver section**:
The part of an Analysis report ("Report issue", "Copy error") that says how the solver got
its answer: each draw's groups and the source of each (the line rules behind its line), or
for an error the harmless stack where it was raised.
_Avoid_: debug info, trace (the trace is the `trace` feature's printout, not in reports)

**Missed line**:
A line that does better than the solver's answer but that no line rule proposes. **Reported**
when a player's feedback says so; **known** once the owner confirms it or the tests find it,
and then listed until a new line rule covers it or it is accepted.
_Avoid_: known gap, bug (it's a missing rule)

**Skipped line**:
A line the line rules proposed but the engine refused a step of (a command, a choice's answer,
a draw group's example hand), so it was dropped and the analysis carried on with the other
lines ([ADR 0007](docs/adr/0007-refused-line-skipped.md)). The odds may be low, never too
high. The page says "1 line couldn't be checked"; reports carry the card, the step and the
reason.
_Avoid_: refused line (the refusal is the engine's; the line is skipped), failed line, error

**Thinning**:
Getting cards out of the deck the player will draw from, so a draw finds an out more often:
playing cards from the hand before a Supporter shuffles the hand back, or searching cards out.
_Avoid_: dumping, deck thinning (just "thinning")

**Free thin**:
A play of a card from the hand before a shuffle-and-draw Supporter that no way left loses
anything by: the card is no piece and no out requires it (a Basic an out requires only by name
in play is benched too, while the Bench keeps room, when its out can never help; one whose out
can help is benched as a requirement, at every level; a card an out requires as a cost is not), what it spends (the attachment, a
Bench spot) no way needs, and what it changes no way reads or can only help. A Tool or a
Stadium is judged by what it does: applied by the engine on this board, it lowers nothing a
way left can do (no cost a way pays rises, no play a way needs is blocked, no Pokémon a way reads
leaves play), and no recovery out not spent could take back a card a way wants that it puts in
the discard pile; a Stadium also needs the goal to want none in play and no other Stadium of the
decklist to be a way (owner, 2026-12-10). Always made (at the two levels with harmless plays),
one rule for every goal. A **costly thin** spends or worsens something a way could use (the last
Bench spot, a Tool slot, the turn's Stadium play another Stadium way wants, the Stadium in play a
way reads, a cost that goes up), ways being left after it: valued made and kept, the better kept.
A play that leaves no way is never made.
(The specs and code also say **harmless play**.)
_Avoid_: dump

**Thinning option**:
How much thinning an analysis tries, set with its goal: **All thinning**, **No thinning
searches** (no search played only to thin, such as one played before a shuffle taking no card a
way needs; no thinnable cards kept apart; what a goal stored
without a level runs at) or **No thinning** (no harmless plays before a shuffle either; where the
goal builder starts). A lower level only drops lines, so its
odds can be lower, never higher; the page says so under the odds.
_Avoid_: thinning mode, thinning setting, speed setting

**Thinnable**:
Of a card in the deck that helps nothing this turn: a search still usable this turn could
take it out as thinning. A **thinning card** is one a line did thin. Draw groups keep apart
how many thinnable cards stay in the deck, only up to what the rest of the turn could still
use ("enough left"); a group that kept them apart names them as drawn ("No outs, Hariyama
drawn"), and the line tree shows that where it tells entries apart. After the turn's last
possible draw nothing is thinnable.
_Avoid_: thin target, junk card, non-out (too wide: most non-outs are no search's)

**Line**:
One sequence of play that reaches (or tries to reach) a goal, shown as a game record.
_Avoid_: path, combo, sequence

**Line tree**:
The solver's answer from a node: at each of the player's decisions the options its line
rules offered, each with its odds, the best one first; at each chance step its draw groups,
each with its chance and its best continuation. Each path through it is a line, and it is
shown one line at a time.
_Avoid_: plan, strategy, game tree

**Position cap**:
The most positions the solver may visit before it gives up with "Too big for now": the budget
in positions, so the same goal gives up or not on any machine. On the page a safety limit
sized by the browser's memory, not by time (M6b 47), with a **memory cap** beside it (the WASM
memory a run may hold); the tests keep their own, lower one.
_Avoid_: timeout, limit (that's the engine's)

**Positions baseline**:
The line rules' odds on each kept node (the small boards, the real nodes, the report
fixtures) and the positions they visited, when the one model's build started. The tests
compare with it: a node that answered then must still answer, with odds no lower, and the
rises show where the positions go.
_Avoid_: benchmark, timing (it counts positions, not seconds)

**Goldfish**:
Playing a deck with no opponent interaction, to see how it sets up. From a decklist alone the
opponent is a passive opponent.
_Avoid_: solo play, sandbox

**Passive opponent**:
The opponent when a game starts from a decklist alone: a 60-card deck of unknown cards in deck,
hand and prizes plus a placeholder Pokémon in the Active Spot, and every turn just a draw and
the end of the turn.

**Placeholder Pokémon**:
A made-up Basic with no attacks, Ability or Weakness, shown as "Opponent's Pokémon": the
passive opponent's Active. The only card not from the card data.

**Sequencing**:
Players' word for the order cards are played in within a turn. Not a name for goals that span
several turns.

**Clairvoyant**:
Allowed to see hidden information (deck order, prizes). The solver never is; a real player
can't do it.

## Cards

**Print**:
One printing of a card, named by set code and number as PTCG Live lists it (`TEF-23`).
Reprints with identical game text collapse to one card.
_Avoid_: card ID (in UI text), version

**Support**:
Whether porytools models a card's effect: supported, or unsupported (treated as blank: it can
be played but does nothing). Shown to users. A card is supported when every part an offered
analysis could read has its effect ([ADR 0006](docs/adr/0006-support-relative-to-offered-analyses.md));
a Pokémon with such a part missing (its Ability, an attack) is unsupported, only those parts
are blank, and the site names them.
_Avoid_: card status (it has two parts), unmodeled (in UI text)

**Vanilla**:
An attack with printed damage and no text (Sprigatito ex's Scratch), or a card whose attacks
are all like that and that has no Ability or rules text. The engine runs vanilla attacks
without a card file; any other attack needs its effect in the Pokémon's card file, or the
engine rejects it (`AttackUnsupported`).
_Avoid_: plain, simple (for these)

**Template**:
A card text, word for word, whose effect porytools knows, so every card printing exactly
that text is supported and verified with no card file of its own (Special Condition:
"Your opponent's Active Pokémon is now Poisoned."). The owner approves each template; near
misses ("… is now Burned and Confused.") don't match.
_Avoid_: pattern, rule (for these)

**Card file**:
One Rust file per card under `solver/src/cards/<set>/`, keyed by the card's display print:
its effect in the `card!` DSL, any one-off hook, and its tests.
_Avoid_: card script (the script is one part of it), effect file

**Script**:
A card effect's steps in order, as the card file's DSL builds them (search, reveal, put
into the hand, shuffle). Plain data, so a half-run effect can be held or cloned.
_Avoid_: program, closure

**Cost** (of a card):
What a card's text makes a condition of playing it, done as part of playing it (Ultra
Ball's "only if you discard 2 other cards"). When it can't be paid, the card can't be
played (`ConditionNotMet`). Not an attack's Energy cost.
_Avoid_: requirement, precondition

**Review**:
Whether a supported card's effect has been checked: verified (no text, an approved template,
or reviewed by the owner) or draft (live, not yet reviewed). Users see "Not yet reviewed" on
draft cards.
