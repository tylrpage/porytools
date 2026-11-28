# 07: Supporters with Lillie's Determination

**Blocked by:** 05 (Card DSL v0 with Ultra Ball and Poké Pad)

**What to build:** Supporter rules and the first draw Supporter.

- One Supporter per turn (a **limit**: a query over this turn's actions).
- Going first can't play a Supporter on turn 1.
- Lillie's Determination: shuffle the hand into the deck, then draw 6 cards; draw 8
  instead with exactly 6 Prize cards remaining (the "prizes remaining" query).

**Seams:**
- Engine: rejections with reasons.
- Per-card tests in the card file.

**Acceptance criteria:**

- [ ] A second Supporter in a turn is rejected (`SupporterAlreadyPlayed`).
- [ ] A Supporter on the first player's turn 1 is rejected (`FirstTurnGoingFirst`).
- [ ] Lillie's Determination with 6 prizes left draws 8; with 5 left it draws 6.
- [ ] The hand (without Lillie's Determination itself) is shuffled into the deck before the
      draw.
