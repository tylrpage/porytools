# 03: Notes on main-line nodes

**Blocked by:** 02 Whatever is open in /replay is a Study

**What to build:** a player can write a **Note** (`GLOSSARY.md`) on any main-line node,
kept in the Study and never in the record. Spec: `docs/replay-viewer.md`, "Goals and
notes" (the note half; goal notes are 07's).

- **Add note** inside a log entry's chevron. Once written, it shows under the entry, always
  visible, with Edit and Delete.
- Plain text, about 500 characters, with a count near the limit.
- A note marker on the timeline, and a small note icon on the log entry (our own SVG,
  labelled).
- Branches (and later, lines) take no notes.

**Seams:**
- web: the Study round trip carries notes.
- Replay page: add, edit and delete a note; the markers.

**Acceptance criteria:**

- [ ] A note added on a node shows under its log entry and survives Copy Study → paste and
      a reload.
- [ ] Past the limit, no more text is taken, and the count shows near it.
- [ ] The timeline and the log entry mark the node; the icon has a label.
- [ ] A branch's log entries have no Add note.
- [ ] Start over asks first once the Study has a note.
