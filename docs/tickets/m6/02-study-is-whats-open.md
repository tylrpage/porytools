# 02: Whatever is open in /replay is a Study

**Blocked by:** none

**What to build:** what's open in `/replay` becomes a **Study** (a record, the goals set at
its nodes, and notes; `GLOSSARY.md`), shareable as a copy-and-paste code. This ticket
carries the Study with only its record: notes (03) and goals (07) add to it later. Spec:
`docs/replay-viewer.md`, "Getting in and out"; `docs/ux-guidelines.md`, "Analysis and
Studies".

- A Study code: versioned JSON, compressed with lz-string, like decklists in the URL. A
  version it doesn't know is refused with a message, never half-read.
- Start screen: **Paste a Study** replaces Game record. A bare record (today's code) opens
  as a Study with no goals or notes. A finished Live import is a Study too.
- Toolbar while a Study is open: **Copy Study** (a "Copied" tip confirms) and **Start
  over**. No paste while a Study is open. Start over asks first only when the Study has
  goals or notes ("This closes the Study. Copy it first to keep it.").
- The open Study is kept in browser storage after every change, as the session is now.

**Seams:**
- web: Study encode → decode round trip; a bare record decodes as an empty Study; an
  unknown version is refused.
- Replay page: paste, copy and start over.

**Acceptance criteria:**

- [ ] Copy Study, Start over, then Paste a Study gives back the same Study.
- [ ] Pasting a bare record code opens it as a Study with no goals or notes.
- [ ] A code with an unknown version shows a message and opens nothing.
- [ ] Start over with no goals or notes closes at once; with them, it asks first with the
      wording above.
- [ ] A reload keeps the open Study.
