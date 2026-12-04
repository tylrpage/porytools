# 02: Know a better line?

**Blocked by:** 01 The site runs one search per goal

**What to build:** every answer, and "Too big for now", has **Know a better line?**. It opens
a box ("The line you'd play, or what looks wrong") and a **Copy** button for the versioned
feedback JSON the player sends the owner. Spec: `docs/solver.md`, "Missed lines" (the JSON's
shape); `docs/ux-guidelines.md`, "Analysis and Studies". `notConsidered` is empty until ticket
03 fills it from the answer.

**Seams:**
- TS: answer + goal + node + Study + the player's text → the feedback JSON, checked against
  the spec's example field by field.
- page: the button on an answer and on "Too big for now", the box, Copy puts the JSON on the
  clipboard.

**Acceptance criteria:**

- [ ] The JSON has `format: "porytools-feedback"`, `version: 1`, the node, the player's turn
      as the UI says it, the goal as the Study stores it and as text, the answer (odds and
      line as log sentences), the outs, `notConsidered`, the card-support version, the text
      and the Study code.
- [ ] "Too big for now" gives the same JSON with no answer.
- [ ] The button shows on every answer and on "Too big for now", never on "Not available
      yet".
