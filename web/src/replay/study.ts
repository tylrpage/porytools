// A Study: a record, plus later the goals set at its nodes and notes (GLOSSARY.md). Shared as
// a code: versioned JSON compressed with lz-string, like decklists in the URL. A bare game
// record opens as a Study with nothing else.
import LZString from 'lz-string'
import type { GameRecord } from '../game/solver.ts'

export interface Study {
  record: GameRecord
}

const FORMAT = 'porytools-study'
const VERSION = 1

export type Decoded = { study: Study } | { error: string }

export function encodeStudy(study: Study): string {
  const body = { format: FORMAT, version: VERSION, record: study.record }
  return LZString.compressToEncodedURIComponent(JSON.stringify(body))
}

/** Whether the Study holds work that closing it would lose (goals or notes: tickets 03, 07). */
export function studyHasWork(study: Study): boolean {
  void study
  return false
}

const notStudy = (why: string): Decoded => ({ error: `Not a Study: ${why}` })
const NEITHER = "this isn't a Study code or a game record."

export function decodeStudy(text: string): Decoded {
  const code = text.trim()
  if (code === '') return { error: 'Paste a Study first.' }
  const json = code.startsWith('{') ? code : LZString.decompressFromEncodedURIComponent(code)
  if (!json) return notStudy(NEITHER)
  let value: { format?: unknown; version?: unknown; record?: unknown } | null
  try {
    value = JSON.parse(json)
  } catch {
    return notStudy(NEITHER)
  }
  if (value?.format === 'porytools-game') return { study: { record: value as GameRecord } }
  if (value?.format !== FORMAT) return notStudy(NEITHER)
  if (value.version !== VERSION)
    return { error: 'This Study is from a newer version of porytools and can’t be opened here.' }
  const record = value.record as GameRecord | undefined
  if (record?.format !== 'porytools-game') return notStudy('it holds no game record.')
  return { study: { record } }
}
