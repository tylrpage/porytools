# 33: Thin before the shuffle, more draws dominate, a second Ability copy isn't an out

**Blocked by:** 35 Cheap tests for speed-up rules (its kept answers, helper and test-only
cards are what these rules' tests use)

**What to build:** three exact rules that cut what the solver tries before a big draw, so a
turn like node 44 of the Lucario sample ("Solrock and Riolu in hand", this turn) stops
trying every order of play before Lillie's Determination. Spec: `docs/solver.md`, "Sure-out
groups and the rules before a draw", steps 1 to 3, each with its exactness argument and the
owner's worked example (owner grill, 2026-12-03). In short:

1. **A second copy of an Ability isn't an out.** A Pokémon counts as an out for an Ability
   usable once a turn by name only when no copy in play already gives it. At node 44 a
   Lunatone is on the Bench, so the one in hand isn't an out (owner): it can't use Lunar
   Cycle again. It is then a harmless card for rule 2, and the result's outs list drops it.
2. **Thin before the shuffle.** For a hand goal of "at least" counts, while a harmless play
   is left of a card that is neither an out nor a goal card, a Supporter that shuffles the
   hand into the deck and draws n isn't tried yet: playing the harmless card first is at
   least as good (the coupling argument in the spec). Only while nothing the player may
   still use reads the hand's or deck's size. Outs are never forced: Ultra Ball before
   Lillie's is still compared with keeping it.
3. **More draws dominate.** Between two Supporters of that same shape, the one drawing more
   dominates for a hand goal, both played from the hand and picked by a search (Meowth ex
   takes Lillie's over Judge). Iono is a different shape and stays out. Dormant on real
   decks until Judge has a card file.

**Harmless, defined by what a card can do** (owner, 2026-12-03): a card is harmless for a
hand goal when none of its effects can move a card between zones (draw, search, discard,
shuffle the hand or a Pokémon into the deck, put a card into play, take one back from the
discard pile). Effects on damage, switching an Active, Special Conditions and a deck shuffle
alone are harmless. A new kind of effect isn't harmless until it is classified. This replaces
today's list (Items that only switch or give a Special Condition, and Stadiums), so Premium
Power Pro stays harmless when it gets a card file. It is used both by rule 2 and by the
inert cards that already use the list.

**Seams:**
- Solver: decklist + goal → odds and positions searched, each rule on and off against the
  plain search on a small board (same odds, fewer positions with it on).
- Outs: node + goal → the result's outs, for rule 1 (the second Lunatone missing; still
  listed when no copy is in play).
- "Looks safe but isn't": a test-only card that reads the hand's size keeps rule 2 off; a
  test-only draw-4 Supporter for rule 3; a test-only Item with a damage-only effect counted
  harmless, and one with an unclassified effect not.

**Acceptance criteria:**

- [ ] Rule 1: with a Lunatone in play, another Lunatone isn't in the outs (result and
      classes); with none in play it is. The same odds on and off.
- [ ] Rule 2: on a Lillie's board with blank Items in hand, the same odds as the plain search
      and fewer positions; a hand-size reader in the deck list keeps it off.
- [ ] Rule 3: with Lillie's and a test-only draw-4 Supporter (in hand, and to pick with
      Meowth ex), the same odds as the plain search and fewer positions.
- [ ] Harmless by effect: the damage-only test Item is harmless, an unclassified effect
      isn't; the existing inert-card tests still pass.
- [ ] Each rule's test fails when the rule is loosened (checked once by hand).
- [ ] The whole crate passes, with the 812 kept comparisons.
