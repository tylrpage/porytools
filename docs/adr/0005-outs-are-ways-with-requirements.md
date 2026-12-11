# Outs are ways with requirements

An out was a card in the deck that, drawn, could reach the goal. What outs needed (the Basic
Fighting Energy Lunar Cycle discards) was a separate "needed" list, and what the draw groups
kept apart came from five lists: the goal's cards, outs, needed cards, cards a discard filter
passes, cards an effect reads in play. The last two were worked out from the whole decklist,
so a card stayed tracked after the only effect that read it was used (ticket M6a 13), and no
line rule searched for a card an Ability needed (found in M6a 12). So an **out** becomes a
way to the goal this turn, wherever it is (deck, hand or in play): a card the goal names, a
card or Ability that can bring a goal card or another out, or a card that meets an out's unmet
**requirement** of a kind or name (owner grill, 2026-12-04). Lunar Cycle on the Lunatone in
play is an out; the Energy is one while Lunar Cycle still lacks it. The draw groups keep apart
the goal's cards, the outs not **spent**, and what legality and knowledge read; rule 2 searches
for any kind of out, each kind an option.

**Spent and covered are kept apart.** An out is spent once it can't be used again this turn
(its Ability used, the turn's Supporter played, no copy left anywhere it could still be used,
a Bench with no room for it); spent never comes back later in the turn, so it may change what
the draw groups keep apart and stay exact. A requirement is **covered** when the hand already
meets it for every use left; a later shuffle of the hand can undo that, so covered only
changes which lines are proposed, never how they are valued.

**Considered options:** keeping "needed" and fixing tracking with per-reason lapse rules
(ticket 13 as written: the same result, with five reasons each needing its own rule); letting
covered merge draw groups too (not monotone across a shuffle, so it would need an argument of
its own, for little gain); counting a copy in the deck as still usable only when a draw or
search left could bring it (the same answer wherever tracking is read, since the draw being
grouped can always bring it, and more work at every position).

**Consequences:** requirements are read from the card files' scripts by DSL word, never by
card name, so the out code grows by word, not by card (Lunar Cycle's requirements live in
Lunatone's card file). Requirements by count (Ultra Ball's two discards, Bench room) stay room, met
by any card; no card becomes an out by paying them. The page's outs list adds Abilities in
play not spent and cards in the hand, and drops spent outs. Built for In hand goals first;
other goal kinds add their requirements (an attack's Energy) when the line rules take them.

**Extended for the Can attack goal** (owner grill, 2026-12-05, M6b; `docs/solver.md`, "Can
attack goal"): a goal of another kind turns into **missing pieces** (the Pokémon in play, in
the Active Spot, Energy units of types attached to it, nothing stopping it), each with
**ways** that have requirements, as outs do. Ways compete for the turn's limits (the one
manual attachment, the one retreat, the Supporter). A way that a fact of the turn rules out
(as for spent: no later play undoes it) is dropped, and only the ways left make outs. "Only
one attachment and no acceleration in the decklist, and the retreat needs it too: a switching
card is needed" is such a fact.

**Extended: a requirement of a way has ways of its own** (owner, 2026-12-10, #122, M6b 54):
"the rule should not be specific to benching a basic so an ability can be used, instead it
should be a general rule that treats requirements of a way as ways." An unmet requirement of a
kind or name, of a way not spent, is a missing piece: "in play" an In play piece, "in the hand"
an In hand piece, with the ways a goal's piece of that kind gets (played from the hand,
searched for then played, drawn). Those ways compete with the goal's own pieces and lose: a
requirement never takes a Bench spot or a limit a way to the goal needs. A way whose cost takes
only cards the goal is missing can never help (paying it takes the card it would draw for), so
no play is made toward its requirements; it stays an out for the draw groups, which only keeps
more apart. A requirement's play is proposed, then valued exactly as any other, so the odds
stay sound.
