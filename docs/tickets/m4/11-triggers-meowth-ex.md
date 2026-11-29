# 11: Triggered effects with Meowth ex

**Blocked by:** 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** triggered effects (`docs/engine.md`, "Effect kinds", "Trigger points")
through Meowth ex (POR-62), Last-Ditch Catch: "Once during your turn, when you play this
Pokémon from your hand onto your Bench, you may use this Ability. Search your deck for a
Supporter card, reveal it, and put it into your hand. Then, shuffle your deck. You can't use
more than 1 Ability that has "Last-Ditch" in its name each turn."

- The trigger fires on "played from your hand onto your Bench" (not when an effect such as
  Precious Trolley puts it onto the Bench, not as the Active in setup).
- The "may" is a choice when it's played. Only a yes counts toward the player's
  Last-Ditch limit (the existing `ability_uses_this_turn` query). (Owner, 2026-11-28.)
- When one player controls several triggers at once, they choose the order (a choice).

**Seams:**
- Per-card tests in the card file.
- Engine: simultaneous triggers → an order choice.

**Acceptance criteria:**

- [ ] Playing Meowth ex from hand to the Bench offers the "may"; yes searches for a
      Supporter, reveals it, and shuffles.
- [ ] Benching it with Precious Trolley doesn't trigger it: the Ability needs it played from
      the hand onto the Bench, and Trolley puts it straight onto the Bench (owner,
      2026-11-29; Buddy-Buddy Poffin can't take a 170 HP Meowth ex).
- [ ] A second Meowth ex played the same turn after a yes isn't offered the Ability; after
      a no, it is.
- [ ] Two triggers at once give their controller an order choice.
