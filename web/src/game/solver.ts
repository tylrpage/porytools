// The Rust solver core (../solver), compiled to WASM by `npm run wasm`. Records and
// states cross as JSON; their types are generated from the Rust ones (./types, by ts-rs).
import type { CardDb } from '../cards/db.ts'
import init, * as wasm from './wasm/porytools_solver.js'
import type { ImportInput } from './types/ImportInput'
import type { ImportResult } from './types/ImportResult'
import type { PrizeQuestion } from './types/PrizeQuestion'
import type { Record as GameRecord } from './types/Record'
import type { RecordError } from './types/RecordError'
import type { State } from './types/State'

export type { GameRecord, ImportInput, ImportResult, PrizeQuestion, RecordError, State }

export interface Solver {
  /** The state at `node` (default: the end of the main line). Throws on a bad record. */
  fold(record: GameRecord, node?: number): State
  /** Every consistency error, on all branches. */
  check(record: GameRecord): RecordError[]
  /** An all-seeing record as `player` sees it. */
  project(record: GameRecord, player: 0 | 1): GameRecord
  /** Whether pasted text looks like a PTCG Live log. */
  isLiveLog(text: string): boolean
  /** Imports a PTCG Live log with your decklist and answers (docs/live-import.md). */
  importLive(log: string, db: CardDb, input: ImportInput): ImportResult
  /** Your prizes for an import: the ones taken, and what each unknown one could be. */
  prizeQuestion(log: string, db: CardDb, input: ImportInput): PrizeQuestion
}

/** The card data the importer needs: every card named in the log or the decklist. */
function importCards(log: string, db: CardDb, input: ImportInput) {
  const listed = new Set(input.decklist.map(([print]) => db.cardOfPrint(print)?.id))
  return db.cards.filter((c) => listed.has(c.id) || log.includes(c.name))
}

const solver: Solver = {
  fold: (record, node) => JSON.parse(wasm.fold(JSON.stringify(record), node)) as State,
  check: (record) => JSON.parse(wasm.check(JSON.stringify(record))) as RecordError[],
  project: (record, player) =>
    JSON.parse(wasm.project(JSON.stringify(record), player)) as GameRecord,
  isLiveLog: (text) => wasm.is_live_log(text),
  importLive: (log, db, input) =>
    JSON.parse(
      wasm.import_live(log, JSON.stringify(importCards(log, db, input)), JSON.stringify(input)),
    ) as ImportResult,
  prizeQuestion: (log, db, input) =>
    JSON.parse(
      wasm.prize_question(log, JSON.stringify(importCards(log, db, input)), JSON.stringify(input)),
    ) as PrizeQuestion,
}

let loading: Promise<Solver> | undefined

/**
 * Loads the WASM module once. In the browser it fetches the `.wasm` file Vite bundles; tests
 * pass the file's bytes instead.
 */
export function loadSolver(bytes?: BufferSource): Promise<Solver> {
  loading ??= init(bytes ? { module_or_path: bytes } : undefined).then(() => solver)
  return loading
}
