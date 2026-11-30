# 02: Your deck and prize lists: Known in your deck / Not seen yet

**Blocked by:** 01 (Prizes face down until your first deck search)

**What to build:** the **prize candidates** query and the groups it feeds
(`docs/replay-viewer.md`, "Knowledge"; `docs/ux-guidelines.md`, partly known piles;
`GLOSSARY.md`, Replay knowledge). Your deck list shows Top, Bottom (when known), **Known in
your deck** (cards that must be in the deck and can't be prizes) and **Not seen yet** (every
card that could still be a prize). Your prize list shows the same Not seen yet group with a
line under its heading, "47 cards: 41 in your deck, 6 in your prizes", and after your first
search the prizes as one group. A list with only one group has its heading as the only
title; "Order not known" under each pile's own sections replaces "Any order". No per-card
odds.

Known in your deck holds only what's certain. A draw can lower it: with one Boss's Orders
known in the deck and another that could be a prize, drawing a Boss's Orders leaves none
known in the deck, since the drawn one may have been the known one. The query's row is
drafted in the registry in `docs/game-format.md`; keep it current.

**Seams:**
- Rust: record + node + viewer → knowledge (the two groups and the split counts), on real
  Live logs, and hand-made records for the draw case.
- Replay page: the deck and prize lists rendered at chosen nodes.

**Acceptance criteria:**

- [ ] At the start of a real Live import, your deck list is one group, Not seen yet, with
      no Known in your deck heading, and the prize list's line gives the deck / prize split.
- [ ] A card shuffled back into your deck from your hand shows under Known in your deck.
- [ ] The Boss's Orders draw case above leaves Known in your deck without it.
- [ ] Taking a prize removes that card from Not seen yet and updates the split.
- [ ] After your first deck search, Not seen yet is gone: the deck list shows the deck's
      cards and the prize list the prizes, each under one title, "Order not known".
