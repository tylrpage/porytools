// The Rust solver core (../solver), compiled to WASM by `npm run wasm`. Records and
// states cross as JSON; their types are generated from the Rust ones (./types, by ts-rs).
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import type { ImportJob, ImportReply } from './importWorker.ts'
import init, * as wasm from './wasm/porytools_solver.js'
import type { ImportInput } from './types/ImportInput'
import type { ImportResult } from './types/ImportResult'
import type { Knowledge } from './types/Knowledge'
import type { PrizeQuestion } from './types/PrizeQuestion'
import type { Record as GameRecord } from './types/Record'
import type { RecordError } from './types/RecordError'
import type { State } from './types/State'

export type { GameRecord, ImportInput, ImportResult, Knowledge, PrizeQuestion, RecordError, State }

export interface Solver {
  /** The state at `node` (default: the end of the main line). Throws on a bad record. */
  fold(record: GameRecord, node?: number): State
  /** What `viewer` knew at `node` (default: the start): replay knowledge
   *  (docs/replay-viewer.md, Knowledge). `'both'`: Both players, each side as its owner knew
   *  it (an all-seeing record only). One viewer: their opponent's side has the opponent's
   *  deck list, by card name from `db`. Throws for another player's record. */
  knowledge(
    record: GameRecord,
    node: number | undefined,
    viewer: 0 | 1 | 'both',
    db: CardDb,
  ): Knowledge
  /** The Pokémon in play (by bottom card) that used their Ability this turn. */
  abilitiesUsed(state: State): number[]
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

/** The card data the importer needs, as JSON: every card named in the log or the decklist.
 *  Remembered for the last log and list, since every step of an import asks again. */
let lastCards: { db: CardDb; log: string; deck: string; json: string } | undefined
function importCards(log: string, db: CardDb, input: ImportInput): string {
  const deck = JSON.stringify(input.decklist)
  if (lastCards?.db === db && lastCards.log === log && lastCards.deck === deck)
    return lastCards.json
  const json = JSON.stringify(cardDataFor(db, input.decklist, log))
  lastCards = { db, log, deck, json }
  return json
}

/** The card names of every print a record holds, as a JSON object by print (the WASM
 *  `knowledge` groups the opponent's cards by name). Remembered per record and card data. */
const namesOf = new WeakMap<GameRecord, { db: CardDb; json: string }>()
function cardNames(record: GameRecord, json: string, db: CardDb): string {
  const known = namesOf.get(record)
  if (known?.db === db) return known.json
  const names: { [print: string]: string } = {}
  for (const [, text] of json.matchAll(/"([^"\\]+)"/g)) {
    const card = text in names ? undefined : db.cardOfPrint(text)
    if (card) names[text] = card.name
  }
  const out = JSON.stringify(names)
  namesOf.set(record, { db, json: out })
  return out
}

/** The card data the WASM gets for a decklist (and a log's text, for an import): every card
 *  in the list or named in the text, plus the Pokémon each of them evolves from, all the way
 *  down. The engine needs those: Rare Candy checks a Stage 2 against the Stage 1 between it
 *  and the Basic, and a deck can run Rare Candy with no Stage 1. */
export function cardDataFor(
  db: CardDb,
  decklist: readonly (readonly [string, number])[],
  text: string,
): Card[] {
  const listed = new Set(decklist.map(([print]) => db.cardOfPrint(print)?.id))
  const picked = new Set(db.cards.filter((c) => listed.has(c.id) || text.includes(c.name)))
  const names = new Set([...picked].map((c) => c.name))
  for (const card of picked) {
    const from = card.kind === 'pokemon' ? card.evolvesFrom : undefined
    if (from && !names.has(from)) {
      names.add(from)
      for (const c of db.cards) if (c.name === from) picked.add(c)
    }
  }
  return db.cards.filter((c) => picked.has(c))
}

const solver: Solver = {
  fold: (record, node) => JSON.parse(wasm.fold(JSON.stringify(record), node)) as State,
  knowledge: (record, node, viewer, db) => {
    const json = JSON.stringify(record)
    const view = viewer === 'both' ? undefined : viewer
    return JSON.parse(wasm.knowledge(json, node, view, cardNames(record, json, db))) as Knowledge
  },
  abilitiesUsed: (state) => JSON.parse(wasm.abilities_used(JSON.stringify(state))) as number[],
  check: (record) => JSON.parse(wasm.check(JSON.stringify(record))) as RecordError[],
  project: (record, player) =>
    JSON.parse(wasm.project(JSON.stringify(record), player)) as GameRecord,
  isLiveLog: (text) => wasm.is_live_log(text),
  importLive: (log, db, input) =>
    JSON.parse(
      wasm.import_live(log, importCards(log, db, input), JSON.stringify(input)),
    ) as ImportResult,
  prizeQuestion: (log, db, input) =>
    JSON.parse(
      wasm.prize_question(log, importCards(log, db, input), JSON.stringify(input)),
    ) as PrizeQuestion,
}

/**
 * Runs the Live log import (`importLive`, `prizeQuestion`) off the main thread, in a Web
 * Worker with its own copy of the WASM solver, so a long import never freezes the page.
 * Where there's no Worker (tests under jsdom) it has `sync` instead: the same calls on the
 * main thread, which the page then makes while rendering.
 */
export interface ImportRunner {
  importLive(log: string, db: CardDb, input: ImportInput): Promise<ImportResult>
  prizeQuestion(log: string, db: CardDb, input: ImportInput): Promise<PrizeQuestion>
  sync?: Pick<Solver, 'importLive' | 'prizeQuestion'>
}

let runner: ImportRunner | undefined

/** The import runner (one worker for the whole site, started on first use). */
export function importRunner(solver: Solver): ImportRunner {
  if (runner) return runner
  if (typeof Worker === 'undefined') {
    runner = {
      importLive: async (log, db, input) => solver.importLive(log, db, input),
      prizeQuestion: async (log, db, input) => solver.prizeQuestion(log, db, input),
      sync: solver,
    }
    return runner
  }
  const worker = new Worker(new URL('./importWorker.ts', import.meta.url), { type: 'module' })
  const waiting = new Map<number, { resolve(json: string): void; reject(e: Error): void }>()
  let next = 0
  worker.onmessage = ({ data }: MessageEvent<ImportReply>) => {
    const job = waiting.get(data.id)
    waiting.delete(data.id)
    if ('json' in data) job?.resolve(data.json)
    else job?.reject(new Error(data.error))
  }
  worker.onerror = (e) => {
    for (const job of waiting.values()) job.reject(new Error(e.message || 'The import failed'))
    waiting.clear()
  }
  const call = (fn: ImportJob['fn'], log: string, db: CardDb, input: ImportInput) =>
    new Promise<string>((resolve, reject) => {
      const id = next++
      waiting.set(id, { resolve, reject })
      const job: ImportJob = {
        id,
        fn,
        log,
        cards: importCards(log, db, input),
        input: JSON.stringify(input),
      }
      worker.postMessage(job)
    })
  runner = {
    importLive: async (log, db, input) =>
      JSON.parse(await call('importLive', log, db, input)) as ImportResult,
    prizeQuestion: async (log, db, input) =>
      JSON.parse(await call('prizeQuestion', log, db, input)) as PrizeQuestion,
  }
  return runner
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
