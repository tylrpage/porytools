# 04: Viewpoint "Both players"

**Blocked by:** 01 (Prizes face down until your first deck search)

**What to build:** the Viewpoint menu's **Everyone** becomes **Both players**
(`docs/replay-viewer.md`, "Knowledge"; `GLOSSARY.md`, Viewpoint). On an all-seeing record it
shows each side as its owner knew it: both hands face up, each player's prizes face down
until that player's first deck search, an unsearched deck's contents unknown. The record's
full truth never shows in the replay view (it stays on the internal test board). Owner call
(2026-11-30): a player knows at least as much about their own cards as their opponent does,
so each side as its owner knew it is the union of both players' knowledge; the rare case of
the opponent seeing cards their owner hasn't is ignored for now.

**Seams:**
- Rust: all-seeing record + node, Both players → knowledge, equal per side to that side's
  owner's knowledge.
- Replay page: the Viewpoint menu and the board under Both players.

**Acceptance criteria:**

- [ ] The menu reads Both players / Player 1 / Player 2, still only for all-seeing records.
- [ ] On an all-seeing sample, Both players shows both hands face up and both players'
      prizes face down until each one's first deck search.
- [ ] Each side's deck and prize lists under Both players match that side's own viewpoint.
