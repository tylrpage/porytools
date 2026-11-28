# 10: Activated Abilities with Dudunsparce

**Blocked by:** 04 (Evolving and retreating), 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** activated effects (`docs/engine.md`, "Effect kinds"): an Ability is a
legal command while its condition holds. First card: Dudunsparce (PRE-80), Run Away Draw:
"Once during your turn, you may draw 3 cards. If you drew any cards in this way, shuffle
this Pokémon and all attached cards into your deck."

- Once per turn per Pokémon: the existing `abilities_used_this_turn` query (an evolved or
  newly played Pokémon is a new Pokémon).
- The effect shuffles a Pokémon in play and its attached cards into the deck (leaving
  play); if it was Active, the player promotes a new Active.
- Unsupported Pokémon can't use their Ability (that rule is ticket 16; here only the
  supported path).

**Seams:**
- Per-card tests in the card file.
- The existing query tests for `abilities_used_this_turn`.

**Acceptance criteria:**

- [ ] Run Away Draw draws 3 and shuffles Dudunsparce, its lower stage and its attached
      cards into the deck.
- [ ] With an empty deck nothing is drawn and Dudunsparce stays.
- [ ] Two Dudunsparce can each use it once in a turn; one can't use it twice.
