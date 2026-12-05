# 13: Tracking reads what the rest of the turn can still use

**Blocked by:** none (11 done)

**What to build:** the missed line found in 11 (owner, 2026-12-04), as a general rule: **a
card is tracked only while something the rest of the turn can still do reads it.** On the
Lunar Cycle board of 11 with Blank Supporters and 3 Basic Fighting Energy left in the deck,
once Lunar Cycle is used the reference attaches a Basic Fighting Energy drawn before the
Supporter's shuffle (one card thinned): 76.48% ("Riolu in hand") and 17.20% ("2 Riolu"), to the
rules' 76.10% and 16.14%. The rules can't, because Lunar Cycle's discard filter keeps the
Energy tracked all turn: `Thin`'s `discards` and `read_in_play` (`solver/src/solver/thin.rs`)
are worked out once from the whole decklist, not from the turn.

Each reason a card is tracked, and when it lapses:

| Why it's tracked | When it lapses |
|---|---|
| The goal names it | Never (In hand) |
| A drawing Supporter as an out | The turn's Supporter is spent; a better one in hand that does nothing else (both built in 11) |
| A Basic whose Ability draws or searches | Its name's once-per-turn Ability used, or no Bench room |
| A card a cost needs | The Ability used (built: `needed` reads `usable_in_play`) |
| **A discard filter passes it** | **Every effect with that filter spent** (today: never) |
| **An effect reads it in play** | **Every effect that reads it spent** (today: never) |

- **Still usable** means usable now, or by a card that can still reach play this turn (in the
  hand, or in the deck or pool that a draw or search could bring, and playable: the
  Supporter not spent for a Supporter's filter, the name's once-per-turn limit not used for
  an Ability's, Bench room for a Basic's). Counting cards that can still arrive keeps the rule
  monotone: a card never becomes tracked again later in the turn.
- **One place decides it.** The harmless test (`Thin::unread`, `Thin::harmless_play`) and
  the draw groups' classes (`Search::draw_groups`) read the filters and in-play reads still
  usable from the position, not the decklist's. Rulings 1 and 2 of 11 become cases of it
  where that fits; Judge stays an out (owner, 2026-12-04).
- **The exactness argument** in `docs/solver.md` already rests on "what makes a card tracked
  only goes away as the turn goes on"; extended to say what "still usable" counts and why it
  only shrinks. The check of 05 (`SolveError::NotExact`) still runs at every later draw.

Out of scope: ticket 12's "the hand already holds enough of a needed card" (it only changes
which line is proposed; counting it when valuing needs its own argument). Goals that read
more than the hand.

**Seams:**
- solver: the Lunar Cycle board with Blank Supporters and 3 Basic Fighting Energy in the deck
  (`draw_before_shuffle.rs`), "Riolu in hand" and "2 Riolu": equal to the reference search
  (76.48%, 17.20%), the Energy attached before the Supporter.
- solver: the same board with a second Pokémon whose Ability discards a Basic Fighting Energy
  still in the deck (a test-only card if none fits): the Energy stays tracked, equal to the
  reference search.
- solver: a filter from a Supporter once the turn's Supporter is spent no longer tracks its
  cards, equal to the reference search.
- solver: node 44 (88.55%), node 44 with the Energy in hand (92.28%) and node 26 (99.91%)
  keep their odds; positions before and after printed.
- solver: the kept small boards and the real nodes' missed-lines check pass, with any line it
  now finds removed from `missed-lines.json`.

**Acceptance criteria:**

- [ ] A discard filter or an in-play read tracks a card only while an effect with it is still
      usable this turn, counting cards that can still reach play.
- [ ] The Fighting-in-the-deck board equals the reference search.
- [ ] A filter still reachable from the deck keeps its cards tracked.
- [ ] The exactness argument in `docs/solver.md` says what "still usable" counts and why it
      only shrinks.
- [ ] The missed line of 11 is marked fixed by this ticket.
