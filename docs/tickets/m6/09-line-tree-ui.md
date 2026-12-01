# 09: The line tree on the Analysis tab

**Blocked by:** 06 The Analysis tab · 08 The line tree in Rust

**What to build:** under a result, the line tree a player can read and step through on the
board. Spec: `docs/replay-viewer.md`, "The line tree" and "The Analysis tab" (phone);
`docs/ux-guidelines.md`, "Trees open along the likeliest path", "Looking at a line never
changes the Study".

- An indented outline. A decision row is one action in its log sentence with its thumbnail
  (a card's play and its choices are one row, never a row per engine command).
- A chance row ("Draw for turn") has one outcome per result, likeliest first: "Rare Candy ·
  34% · then 72%". The top 4 show, the rest behind "n more draws"; outcomes with no way to
  the goal merge into "Anything else · 41% · 0%".
- It opens along the likeliest line, the others folded. A line ends "Goal reached" or
  "Can't reach the goal".
- Clicking a row opens the line as a temporary branch of the record, shown in the log ("↳
  If you draw Rare Candy (34%)") and as a branch marker on the timeline; the row shown is
  highlighted. **Back to the main line** (or Esc) returns to the goal's node. Lines are
  never in the Study and take no notes.
- Phone: tapping a row closes the sheet and shows the board there; reopening comes back to
  the same place in the tree, scroll included.
- Unsupported cards are marked in the tree.

**Seams:**
- Replay page (solver stubbed with a fixed tree): rows, ordering, merging, unfolding,
  clicking, Back to the main line, phone sheet.

**Acceptance criteria:**

- [ ] A card's play with its choices is one row in its log sentence.
- [ ] Chance outcomes are likeliest first, top 4 then "n more", and no-way outcomes merge
      into Anything else.
- [ ] The tree opens along the likeliest line.
- [ ] Clicking a row shows its board on a branch; Back to the main line and Esc return; Copy
      Study after looking at lines has no branch in it.
- [ ] On a phone, the sheet reopens at the same row and scroll.
