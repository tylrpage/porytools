// A Study: a record, plus later the goals set at its nodes and notes (GLOSSARY.md). Shared as
// a code: versioned JSON compressed with lz-string, like decklists in the URL. A bare game
// record opens as a Study with nothing else.
import LZString from 'lz-string'
import type { GameRecord } from '../game/solver.ts'

/** Where a note sits: a main-line node (the record's node number), or null for the start
 *  (node 0 of a new game). */
export type NoteAt = number | null

/** A player's text on the start or a main-line node; never in the record. */
export interface StudyNote {
  node: NoteAt
  text: string
}

export interface Study {
  record: GameRecord
  notes: StudyNote[]
}

/** About 500 characters (docs/replay-viewer.md, Goals and notes). */
export const MAX_NOTE = 500

const FORMAT = 'porytools-study'
const VERSION = 1

export type Decoded = { study: Study } | { error: string }

export function encodeStudy(study: Study): string {
  const body = { format: FORMAT, version: VERSION, record: study.record, notes: study.notes }
  return LZString.compressToEncodedURIComponent(JSON.stringify(body))
}

/** Whether the Study holds work that closing it would lose (notes now, goals with ticket 07). */
export function studyHasWork(study: Study): boolean {
  return study.notes.length > 0
}

const notStudy = (why: string): Decoded => ({ error: `Not a Study: ${why}` })
const NEITHER = "this isn't a Study code or a game record."

export function decodeStudy(text: string): Decoded {
  const code = text.trim()
  if (code === '') return { error: 'Paste a Study first.' }
  const json = code.startsWith('{') ? code : LZString.decompressFromEncodedURIComponent(code)
  if (!json) return notStudy(NEITHER)
  let value: { format?: unknown; version?: unknown; record?: unknown; notes?: unknown } | null
  try {
    value = JSON.parse(json)
  } catch {
    return notStudy(NEITHER)
  }
  if (value?.format === 'porytools-game')
    return { study: { record: value as GameRecord, notes: [] } }
  if (value?.format !== FORMAT) return notStudy(NEITHER)
  if (value.version !== VERSION)
    return { error: 'This Study is from a newer version of porytools and can’t be opened here.' }
  const record = value.record as GameRecord | undefined
  if (record?.format !== 'porytools-game') return notStudy('it holds no game record.')
  return { study: { record, notes: readNotes(value.notes) } }
}

/** The well-formed notes of a code; a code written before notes has none. */
function readNotes(value: unknown): StudyNote[] {
  if (!Array.isArray(value)) return []
  const notes: StudyNote[] = []
  for (const n of value as Partial<StudyNote>[]) {
    const at = n?.node
    if ((typeof at === 'number' || at === null) && typeof n.text === 'string' && n.text !== '')
      notes.push({ node: at, text: n.text.slice(0, MAX_NOTE) })
  }
  return notes
}
