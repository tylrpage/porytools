# Goal parts declare pieces; line rules belong to pieces

After M6b the solver had two sets of line rules: In hand's (M6a, `rules.rs`), which decide one
play at a time and apply the rules again after each play and each draw, and the pieces'
(M6b 08–11, `attack.rs`), which build whole no-draw plans up front and add draws beside them.
The lower layers were shared (draw groups, the engine's steps, sure outs), but every decision
above them was written twice: which draws to offer, what to play before a shuffle, the thin,
the discard choice. The pieces' copy lacked what In hand's had (searches before the first deck
search, a Basic benched for its drawing Ability, the report, the table of draw values).

Decided (owner grill, 2026-12-08, #66): **one model**. A goal part only declares its
**pieces**; no line rule belongs to a goal part.

- In hand is a piece like the others (the cards the goal wants in the hand at the end; its way
  is holding them). In play is the In play and Active pieces, Can attack all four, Energy
  attached the Energy piece. A later goal kind (Knock Out) adds a piece.
- **Getting rules** get the cards the ways left need into the hand: searches, draw Supporters,
  drawing Abilities, the thin, the plays before a shuffle, taking nothing, the `Prizes` chance.
  Written once; they read only which cards the ways left need and how many.
- **Board rules** use those cards, each attached to a piece: bench, evolve, Rare Candy, attach,
  accelerate, retreat, switch, turn an effect off.
- Everything runs in In hand's loop, one play at a time. The whole-plan builder goes away, and
  each draw group chooses again among the goal's alternatives, the candidates and the ways.

**Why:** a new goal kind then adds a piece and its board rules and gets every draw and search
rule with no copy, and a fix to how draws are valued is made in one place. In hand's loop is
the one kept because it is how a player thinks through a turn, and it is the better tested
half.

**Considered options:** base rules with each goal part's own rules on top (rules would still
hang off goal parts, so an `and` of two kinds needs a third set); keeping two rule sets and
sharing helpers (what M6b did; the gaps above are its cost).

**Consequences:** this doesn't make the solver faster. The cost is in valuing draws (the
number of draw groups), not in proposing lines, and the one model only puts that in one place;
the speed-up session (#60) comes after the goals are on it, so it has real numbers.
