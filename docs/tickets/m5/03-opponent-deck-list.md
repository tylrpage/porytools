# 03: The opponent's deck list: In their deck or hand / Seen this game

**Blocked by:** 01 (Prizes face down until your first deck search)

**What to build:** the opponent's side of replay knowledge (`docs/replay-viewer.md`,
"Knowledge"; `GLOSSARY.md`, Replay knowledge). Their deck list shows Top, Bottom (when
known), then **In their deck or hand** and **Seen this game**.

- In their deck or hand: every card of theirs that went into their deck or hand while you
  knew it (searched and revealed, returned to hand, shuffled in, put on the bottom),
  including the face-up cards in their hand strip. One copy leaves when a card of that name
  is seen coming out of their deck or hand (played, discarded, revealed by a search,
  prized). Their draws don't clear it.
- Seen this game: per card name, the most copies of theirs known at one node, known cards
  in their deck included, as a plain number.

Both queries' rows are drafted in the registry in `docs/game-format.md`; keep them current.

**Seams:**
- Rust: record + node + viewer → knowledge (both groups), on real Live logs.
- Replay page: the opponent's deck list rendered at chosen nodes.

**Acceptance criteria:**

- [ ] A card they searched and revealed into their hand shows face up in the strip and under
      In their deck or hand; playing it removes it.
- [ ] After their hand is shuffled into their deck (Iono), its known cards stay under In
      their deck or hand, and their later draws don't remove them.
- [ ] Seen this game counts two copies seen together as 2, and the same copy seen twice
      (revealed, shuffled in, revealed again) as 1 when no two were known at once.
- [ ] Their prizes stay face down unless revealed.
