# Line rules, not an exhaustive search

The solver was an expectimax over every legal engine command, with speed-ups that each
proved a branch away (M6 10 to 34). It was exact by construction, and no line could be
missed. On real turns it never finished: node 44 of the Lucario sample ("Solrock and Riolu in
hand", a Lillie's Determination drawing 8) went past 20M positions, because the search walks
every order of play before the draw and then every hand the draw can give. Each new speed-up
needed its own exactness argument and tests, and many more were still to come. So the solver
becomes goal-directed (owner grill, 2026-12-03). **Line rules**, generic by effect and
modelled on how a player thinks, propose the plays toward the goal. The engine plays each
step and checks it. Each chance step splits into **draw groups**, keyed by exactly what the
line rules read, with each group's chance from the closed form. The number of positions now
follows the outs, not the deck.

**What the number promises:** it is *sound*: a line's odds are exact for that line and never
above what it really gets. It is *not complete*: the headline is the best line the rules
found, which can be below best play. A better line that no rule proposes is a **missed
line**, found by players' feedback and the tests, and fixed by a new line rule. Rules that
value a line (draw groups, chances, costs by count) still need a written exactness argument.
Rules that propose or skip lines need none: a wrong one only misses a line. No clairvoyance
stays non-negotiable.

**Considered options:** more speed-ups on the expectimax (each one costly to prove, and the
real turns still out of reach); estimates by sampling big chance steps (M6 20: an "About"
number on most real goals); the planner searching every order and combination of out plays
(it grows with the outs in hand, and the line rules already cover what a player weighs).

**Consequences:** this reverses two earlier rules, "search the engine's full commands, no
macro moves" (`CLAUDE.md`, `docs/solver.md` "Search") and "one solver stays" (`docs/solver.md`,
"Outs"). A line rule is a macro move on purpose: its known cost, odds below best play without
saying so, is accepted and covered by feedback. The expectimax and its speed-ups leave the
site and stay in the crate only as the tests' reference, never run automatically when a run
takes over a minute. Estimates and the split across workers go. The milestone is M6a. M6's
unfinished tickets are cancelled.
