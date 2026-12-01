// Runs the solver's odds and line tree off the main thread (docs/replay-viewer.md, Running): a search can
// take seconds or minutes, so each run goes to a Web Worker (analysisWorker.ts) with its own
// copy of the WASM solver. Runs queue and start in the order asked, one per worker; Cancel
// stops the worker running it (a WASM call can't be interrupted) and the next run gets a fresh
// one. One worker for now; more (one per core) is a matter of `workers`.
import type { CardDb } from '../cards/db.ts'
import { cardDataFor, type GameRecord } from './solver.ts'
import type { GoalAnswer } from './types/GoalAnswer'
import type { Going } from './types/Going'
import type { Horizon } from './types/Horizon'
import * as wasm from './wasm/porytools_solver.js'

/** One run's arguments, as the WASM `line_tree` takes them. */
export interface OddsJob {
  /** The record, as JSON. */
  record: string
  /** The node to analyse from (undefined: the start). */
  node: number | undefined
  /** A `Goal`, as JSON. */
  goal: string
  /** When the goal must hold by. */
  horizon: Horizon
  /** The card data the run needs, as JSON (`analysisCards`). */
  cards: string
  /** Going first or second, for a setup horizon on a record that doesn't say. */
  going?: Going
}

/** A run sent to a worker. */
export type AnalysisMessage = OddsJob & { id: number }
/** A worker's answer: a `GoalAnswer` as JSON, or why the run failed. */
export type AnalysisReply = { id: number; json: string } | { id: number; error: string }

/** What the runner needs of a worker (a Web Worker, or a stand-in). */
export interface WorkerLike {
  postMessage(message: AnalysisMessage): void
  onmessage: ((e: { data: AnalysisReply }) => void) | null
  onerror: ((e: { message?: string }) => void) | null
  terminate(): void
}

export interface RunEvents {
  /** A worker took the run. */
  onStart(): void
  onDone(answer: GoalAnswer): void
  onError(message: string): void
}

export interface AnalysisRunner {
  /** Queues a run. Returns its Cancel: a waiting run leaves the queue, a running one's worker
   *  stops. A cancelled run sends no more events. */
  run(job: OddsJob, events: RunEvents): () => void
  /** Stops every run and worker (leaving the page). */
  dispose(): void
}

interface Pending {
  id: number
  job: OddsJob
  events: RunEvents
}

interface Slot {
  worker?: WorkerLike
  running?: Pending
}

/** A runner over `workers` workers made by `spawn`. */
export function createAnalysisRunner(spawn: () => WorkerLike, workers = 1): AnalysisRunner {
  const slots: Slot[] = Array.from({ length: workers }, () => ({}))
  let queue: Pending[] = []
  let next = 0

  const stop = (slot: Slot) => {
    slot.worker?.terminate()
    slot.worker = undefined
    slot.running = undefined
  }

  const finish = (slot: Slot, reply: () => void) => {
    slot.running = undefined
    reply()
    pump()
  }

  const workerFor = (slot: Slot): WorkerLike => {
    if (slot.worker) return slot.worker
    const worker = spawn()
    worker.onmessage = ({ data }) => {
      const run = slot.running
      if (!run || slot.worker !== worker || data.id !== run.id) return
      finish(slot, () =>
        'json' in data
          ? run.events.onDone(JSON.parse(data.json) as GoalAnswer)
          : run.events.onError(data.error),
      )
    }
    worker.onerror = (e) => {
      const run = slot.running
      if (slot.worker !== worker) return
      // A worker that failed outside a run (it couldn't load) is replaced for the next one.
      stop(slot)
      if (run) run.events.onError(e.message || 'The run failed')
      pump()
    }
    slot.worker = worker
    return worker
  }

  function pump() {
    for (const slot of slots) {
      if (slot.running) continue
      const run = queue.shift()
      if (!run) return
      slot.running = run
      workerFor(slot).postMessage({ id: run.id, ...run.job })
      run.events.onStart()
    }
  }

  return {
    run(job, events) {
      const run = { id: next++, job, events }
      queue.push(run)
      pump()
      return () => {
        queue = queue.filter((r) => r !== run)
        const slot = slots.find((s) => s.running === run)
        if (!slot) return
        stop(slot)
        pump()
      }
    },
    dispose() {
      queue = []
      for (const slot of slots) stop(slot)
    },
  }
}

/** A run on the main thread, for where there's no Worker (tests under jsdom). The page has
 *  already loaded the WASM module. */
function inThread(): WorkerLike {
  let stopped = false
  const worker: WorkerLike = {
    onmessage: null,
    onerror: null,
    postMessage(m) {
      setTimeout(() => {
        if (stopped) return
        let reply: AnalysisReply
        try {
          reply = {
            id: m.id,
            json: wasm.line_tree(m.record, m.node, m.goal, m.horizon, m.cards, m.going),
          }
        } catch (e) {
          reply = { id: m.id, error: (e as Error).message ?? String(e) }
        }
        if (!stopped) worker.onmessage?.({ data: reply })
      })
    },
    terminate() {
      stopped = true
    },
  }
  return worker
}

/** The page's runner: Web Workers in the browser, the main thread where there are none. */
export function analysisRunner(): AnalysisRunner {
  return createAnalysisRunner(() =>
    typeof Worker === 'undefined'
      ? inThread()
      : (new Worker(new URL('./analysisWorker.ts', import.meta.url), {
          type: 'module',
        }) as unknown as WorkerLike),
  )
}

/** The card data a run on `record` needs: every card the record names (decklists and the
 *  cards dealt), and what they evolve from. As JSON, for `OddsJob.cards`. */
export function analysisCards(db: CardDb, record: GameRecord): string {
  const prints = new Set<string>()
  JSON.stringify(record, (_, value: unknown) => {
    if (typeof value === 'string' && db.cardOfPrint(value)) prints.add(value)
    return value
  })
  return JSON.stringify(
    cardDataFor(
      db,
      [...prints].map((p) => [p, 1] as const),
      '',
    ),
  )
}
