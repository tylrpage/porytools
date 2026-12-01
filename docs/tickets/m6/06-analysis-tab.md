# 06: The Analysis tab

**Blocked by:** 02 Whatever is open in /replay is a Study · 05 First odds

**What to build:** a player sets an In hand goal at the node they're on and sees its odds.
Spec: `docs/replay-viewer.md`, "The Analysis tab", "The goal builder", "Running", "A
result"; `docs/ux-guidelines.md`, "Analysis and Studies". Goals aren't kept in the Study
yet (07); the line tree is 09's; other goal parts and horizons come with 12–15.

- **Log | Analysis** tab in the log's place (wide view); on a phone, a second bottom button
  **Analysis** opens a full-height sheet like the log.
- With no goal at the node: "Ask how likely you were to reach a goal from here, and how."
  and the builder already open. Else this node's goal cards, then **Add a goal**.
- The builder: the odds page's form, rows of conditions (`(A or B) and C`), with only the
  **In hand** part (a card or built-in group) and the **This turn** horizon. **Find odds**.
- Running in a Web Worker: "Finding odds…" with the seconds so far and **Cancel**; other
  goals wait ("Waiting"); no partial number; moving to another node doesn't cancel it.
  "Already true here" with no number.
- A result: the goal in words and "This turn"; the number in whole percents ("<1%",
  ">99%", 0% and 100% only when exact); "Unsupported cards (treated as blank): …"; "n cards
  aren't reviewed yet"; "Includes k prizes the log doesn't name: the odds count them as in
  your deck." when the record leaves prizes unnamed after the first search.
- Whose knowledge: always the turn player's. On an imported Live record, the opponent's
  turn says "Analysis runs on your turns" with a button to your nearest turn. At the "Ended
  your turn" node, This turn analyses from just before the turn ended.
- Support marks show while the tab or sheet is open, and only then; the support data loads
  the first time it opens.
- UI text says goal, line, odds; never question, solver or called.

**Seams:**
- Replay page (solver stubbed): empty state, builder, running / waiting / cancel, result
  wording, the opponent's turn, support marks.
- One end-to-end test through the real WASM on a small hand-made record.

**Acceptance criteria:**

- [ ] On an import, an In hand goal set mid-turn shows a number that matches the solver's.
- [ ] Two goals run one after the other; the second says Waiting; Cancel stops the first.
- [ ] Percent formatting follows the rules above (tests at 0.003, 0.5, 0.997, exact 0 and 1).
- [ ] The unsupported list, the drafts count and the unnamed-prizes line show when they
      apply, and only then.
- [ ] An opponent's-turn node of an import shows the message and the button.
- [ ] Support marks show only while Analysis is open.
- [ ] The phone sheet opens and closes like the log's.
