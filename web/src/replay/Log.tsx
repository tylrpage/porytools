// The log: every action of the line shown, oldest first under turn headers, after the start
// entry. Tapping an entry jumps there; its changes open behind a chevron (automatically for
// the current action).
import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { unsupportedLabel } from '../cards/support.ts'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import { cardName, partsText, type Described, type LogStep } from './steps.ts'
import { Player, Text } from './Text.tsx'
import Icon from './Icons.tsx'
import { NoteEditor, NoteView } from './NoteBox.tsx'
import type { NoteAt, StudyNote } from './study.ts'
import UnsupportedMark from './UnsupportedMark.tsx'

export interface NoteBook {
  notes: StudyNote[]
  /** Nodes of the record's main line. */
  mainLine: Set<number>
  onChange(notes: StudyNote[]): void
}

interface Entry {
  /** The note's place: the node, or null for the start. */
  node: NoteAt
  /** Its position: 0 is the start, k is after steps[k - 1]. */
  pos: number
  jumpLabel: string
  thumb: ReactNode
  text: ReactNode
  changes: Described[]
  canNote: boolean
}

export default function Log({
  steps,
  at,
  start,
  onJump,
  onBranch,
  noteBook,
  goalNodes,
  onGoals,
  lineStart,
}: {
  steps: LogStep[]
  /** Current position: 0 is the start, k is after steps[k - 1]. */
  at: number
  /** The start entry: "Start of the game", or "New game from your decklist". */
  start: string
  onJump: (pos: number) => void
  onBranch: (node: number) => void
  /** The Study's notes: the start and main-line entries can take one (branches never do). */
  noteBook?: NoteBook
  /** The start and main-line nodes that have goals, with the goals in words. */
  goalNodes?: Map<NoteAt, string>
  /** The goal icon: jump to the node and open Analysis. */
  onGoals?: (node: NoteAt) => void
  /** A line of a goal's tree shown: where it leaves the record, and its label. */
  lineStart?: { pos: number; label: string }
}) {
  const v = useViewer()
  // Entries opened or closed by hand; the rest follow "open when current".
  const [toggled, setToggled] = useState<Map<NoteAt, boolean>>(new Map())
  // The entry whose note is being written (undefined: none).
  const [writing, setWriting] = useState<NoteAt | undefined>(undefined)
  const noteOf = (node: NoteAt) => noteBook?.notes.find((n) => n.node === node)
  const setNote = (node: NoteAt, text: string | null) => {
    if (!noteBook) return
    const rest = noteBook.notes.filter((n) => n.node !== node)
    noteBook.onChange(text === null ? rest : [...rest, { node, text }])
    setWriting(undefined)
  }

  // Keep the current action in view (scrolling the log, not the page).
  const list = useRef<HTMLOListElement>(null)
  useLayoutEffect(() => {
    const box = list.current
    const item = box?.querySelector<HTMLElement>('[aria-current="step"]')
    if (!box || !item) return
    const b = box.getBoundingClientRect()
    const r = item.getBoundingClientRect()
    if (r.top < b.top) box.scrollTop += r.top - b.top
    else if (r.bottom > b.bottom) box.scrollTop += Math.min(r.bottom - b.bottom, r.top - b.top)
  }, [at, steps])

  /** One entry: the jump button over it all, the thumbnail and text, then the chevron with
   *  the changes and the note inside. */
  const entry = ({ node, pos, jumpLabel, thumb, text, changes, canNote }: Entry) => {
    const current = pos === at
    const open = toggled.get(node) ?? current
    const note = noteOf(node)
    return (
      <div
        className={`log-entry${current ? ' current' : ''}${pos > at ? ' later' : ''}`}
        aria-current={current ? 'step' : undefined}
      >
        {/* Covers the whole entry; the card names and buttons sit above it. */}
        <button
          type="button"
          className="log-jump"
          aria-label={jumpLabel}
          onClick={() => onJump(pos)}
        />
        {thumb}
        <span className="log-text">{text}</span>
        {(note || goalNodes?.has(node)) && (
          <span className="log-note-icon">
            {note && <Icon name="note" label="Has a note" />}
            {goalNodes?.has(node) && onGoals && (
              <button
                type="button"
                className="log-goal-icon"
                aria-label={`Has a goal: ${goalNodes.get(node)}. Show it`}
                onClick={() => onGoals(node)}
              >
                <Icon name="goal" />
              </button>
            )}
          </span>
        )}
        {(changes.length > 0 || canNote) && (
          <button
            type="button"
            className="log-chevron"
            aria-expanded={open}
            aria-label={open ? 'Hide the changes' : 'Show the changes'}
            onClick={() => setToggled((m) => new Map(m).set(node, !open))}
          >
            {open ? '▾' : '▸'}
          </button>
        )}
        {open && changes.length > 0 && (
          <ul className="log-changes">
            {changes.map((c, j) => (
              <li key={j}>
                <Text parts={c.text} />
              </li>
            ))}
          </ul>
        )}
        {open && canNote && !note && writing !== node && (
          <button type="button" className="log-add-note" onClick={() => setWriting(node)}>
            Add note
          </button>
        )}
        {writing === node && (
          <NoteEditor
            initial={note?.text ?? ''}
            onSave={(t) => setNote(node, t)}
            onCancel={() => setWriting(undefined)}
          />
        )}
        {note && writing !== node && (
          <NoteView
            text={note.text}
            onEdit={() => setWriting(node)}
            onDelete={() => setNote(node, null)}
          />
        )}
      </div>
    )
  }

  return (
    <ol className="log" ref={list}>
      {/* The start is part of setup. */}
      <li className="log-item">
        <h3 className="log-turn turn-none">Setup</h3>
        {entry({
          node: null,
          pos: 0,
          jumpLabel: start,
          thumb: <span className="log-thumb none" />,
          text: start,
          changes: [],
          canNote: noteBook !== undefined,
        })}
      </li>
      {steps.map((s, i) => {
        const pos = i + 1
        const header = i === 0 ? s.turn !== 0 : steps[i - 1].turnText !== s.turnText
        const side = s.turnOwner === null ? 'none' : v.side(s.turnOwner)
        return (
          <li key={s.node} className="log-item">
            {header && <h3 className={`log-turn turn-${side}`}>{s.turnText}</h3>}
            {lineStart?.pos === pos && <p className="log-branch log-line">↳ {lineStart.label}</p>}
            {s.branches.map((b) => (
              <button
                key={b.node}
                type="button"
                className="log-branch"
                onClick={() => onBranch(b.node)}
              >
                ↳ {b.label}
              </button>
            ))}
            {entry({
              node: s.node,
              pos,
              jumpLabel: `Go to action ${pos}: ${s.actor !== null ? `${v.name(s.actor)}: ` : ''}${partsText(v.db, s.text)}`,
              thumb: s.main ? (
                <button
                  type="button"
                  className="log-thumb"
                  aria-label={`Close-up: ${cardName(v.db, s.main.print)}${unsupportedLabel(v.db, s.main.print)}`}
                  onClick={() => v.show({ kind: 'closeUp', print: s.main!.print })}
                >
                  <CardFace db={v.db} print={s.main.print} />
                  <UnsupportedMark db={v.db} print={s.main.print} />
                </button>
              ) : (
                <span className="log-thumb none" />
              ),
              text: (
                <>
                  {s.actor !== null && (
                    <>
                      <Player player={s.actor} />:{' '}
                    </>
                  )}
                  <Text parts={s.text} />
                </>
              ),
              changes: s.changes,
              canNote: noteBook?.mainLine.has(s.node) ?? false,
            })}
          </li>
        )
      })}
    </ol>
  )
}
