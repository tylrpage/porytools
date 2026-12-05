# 12: Builder and page: In hand, In play, Energy attached and Can attack

**Blocked by:** 11

**What to build:** the builder offers the four parts this turn, combined by `and` / `or` (an
`and` unites the parts' pieces, an `or` spread out as M6a does); stored goals of these kinds
stop reading "Not available yet". The page is In hand's (outs list, line tree, Not
considered) plus one line naming a piece with no way left when the answer is 0% for that
reason. Read `docs/ux-guidelines.md` first; Can attack may be worded "Use attack…".

**Seams:**
- web: the part dropdown offers the four; a Study with a Can attack goal reruns it.
- web: a 0% answer from a piece with no way shows the line ("No way to get 2 more Energy onto
  Mega Lucario ex this turn"); other 0% answers don't.
- web: end to end through the WASM on a Can attack goal from a real node.
- solver: "Can attack Mega Lucario ex and Rare Candy in hand" and an `or` of two attackers.

**Acceptance criteria:**

- [ ] The four parts are offered and combine.
- [ ] The no-way line shows only for that reason.
- [ ] `docs/ux-guidelines.md` holds any new rule.
