# 01: Prizes face down until your first deck search

**Blocked by:** none

**What to build:** the first slice of **replay knowledge**: what the viewpoint player knew at
a node, computed from the record, the node and the viewer, never read straight off the folded
state. A Live import from your viewpoint already holds your prizes' identities (the prize
question fills them in) and the fold knows your deck from the decklist, so the board today
shows more than you knew. This ticket carries one fact through every layer: your prizes are
face down until your first full deck search (`hasSeenDeck`), then face up as a set with
"Order not known" in their list. Works on Live imports and on the Player 1 / Player 2
viewpoints of all-seeing records. Spec: `docs/replay-viewer.md`, "Knowledge".

The knowledge comes back as one generated type per node, so tickets 02–04 add fields to it
rather than new plumbing.

**Seams:**
- Rust: record + node + viewer → knowledge. Expected values from real Live logs (the first
  Ultra Ball / Nest Ball / evolution search), never from the code.
- Replay page: the prize stack and its list rendered at a node before and after the search.

**Acceptance criteria:**

- [ ] On a real Live import, your prizes are face down (stack and list) at every node before
      your first deck search, and face up from that search on.
- [ ] A look at the top N cards (Pokégear 3.0) or the opponent's look at your deck doesn't
      count as your search.
- [ ] A search that finds nothing still counts.
- [ ] The face-up prize list says "Order not known".
- [ ] The opponent's prizes stay face down unless revealed.
