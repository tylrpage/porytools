// The analysis runner (M6a 01): stand-in workers that run the real WASM, one message at a
// time as the test lets them. One goal is one worker call within a position cap; Cancel stops
// the worker, and a queued goal waits for the run before it.
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import {
  answerMessage,
  createAnalysisRunner,
  type AnalysisMessage,
  type AnalysisReply,
  type OddsJob,
  type RunEvents,
  type WorkerLike,
} from './analysis.ts'
import { cardDataFor, loadSolver } from './solver.ts'
import type { GoalAnswer } from './types/GoalAnswer'
import type { SolverReport } from './types/SolverReport'
import wasmDataUrl from './wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import afterFirstSearch from '../../../solver/tests/fixtures/solver-after-first-search.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const db = new CardDb(JSON.parse(cardsJson) as CardData)

/** A stand-in worker: it keeps what it's sent and answers when the test says. */
class StandIn implements WorkerLike {
  inbox: AnalysisMessage[] = []
  terminated = false
  onmessage: ((e: { data: AnalysisReply }) => void) | null = null
  onerror: ((e: { message?: string }) => void) | null = null
  postMessage(m: AnalysisMessage) {
    this.inbox.push(m)
  }
  terminate() {
    this.terminated = true
  }
  /** Answers its oldest message, with the WASM. Whether it had one. */
  step(): boolean {
    const m = this.inbox.shift()
    if (!m || this.terminated) return false
    let reply: AnalysisReply
    try {
      const json = answerMessage(m, (share) => this.onmessage?.({ data: { id: m.id, share } }))
      reply = { id: m.id, json }
    } catch (e) {
      reply = { id: m.id, error: (e as Error).message }
    }
    this.onmessage?.({ data: reply })
    return true
  }
}

function runner(cap?: number) {
  const spawned: StandIn[] = []
  const run = createAnalysisRunner(() => {
    const w = new StandIn()
    spawned.push(w)
    return w
  }, cap)
  const live = () => spawned.filter((w) => !w.terminated)
  /** The live worker answers until none has a message left. */
  const drain = () => {
    while (live().some((w) => w.inbox.length > 0)) for (const w of live()) w.step()
  }
  return { runner: run, spawned, live, drain }
}

/** Records a run's events. */
function events() {
  const seen = {
    started: false,
    shares: [] as number[],
    answer: undefined as GoalAnswer | undefined,
    tooBig: false,
    notAnsweredYet: false,
    error: '',
    solver: undefined as SolverReport | undefined,
  }
  const events: RunEvents = {
    onStart: () => (seen.started = true),
    onShare: (share) => {
      // Shares come before the answer.
      expect(seen.answer).toBeUndefined()
      seen.shares.push(share)
    },
    onDone: (a) => (seen.answer = a),
    onTooBig: () => (seen.tooBig = true),
    onNotAnsweredYet: () => (seen.notAnsweredYet = true),
    onError: (e, solver) => {
      seen.error = e
      seen.solver = solver
    },
  }
  return { seen, events }
}

// After a first deck search (the prizes known), "Makuhita in hand": the line rules answer.
const AFTER = JSON.parse(afterFirstSearch) as {
  nodes: unknown[]
  players: { decklist: [string, number][] }[]
}

function job(atLeast: number): OddsJob {
  return {
    record: afterFirstSearch,
    node: AFTER.nodes.length - 1,
    goal: JSON.stringify({ part: 'inHand', cards: { names: ['Makuhita'] }, atLeast }),
    horizon: 'thisTurn',
    cards: JSON.stringify(cardDataFor(db, AFTER.players[0].decklist, '')),
  }
}

describe('the analysis runner', () => {
  it('answers a goal in one worker call', () => {
    const { runner: r, spawned, drain } = runner()
    const run = events()
    r.run(job(1), run.events)
    drain()
    expect(run.seen.answer?.kind).toBe('odds')
    expect(spawned).toHaveLength(1)
    expect(spawned[0].terminated).toBe(true)
  })

  it('passes on the share finished as the run goes, 1 by its answer', () => {
    const { runner: r, live, drain } = runner()
    const run = events()
    r.run(job(1), run.events)
    drain()
    expect(run.seen.answer?.kind).toBe('odds')
    expect(run.seen.shares.at(-1)).toBe(1)
    expect(run.seen.shares).toEqual([...run.seen.shares].sort((a, b) => a - b))
    expect(live()).toHaveLength(0)
  })

  it("carries the solver section: an answer's draws", () => {
    const { runner: r, drain } = runner()
    const run = events()
    r.run(job(1), run.events)
    drain()
    const answer = run.seen.answer
    if (answer?.kind !== 'odds') throw new Error('no odds')
    expect(answer.solver.draws).toEqual(expect.any(Array))
  })

  it("says a goal the line rules don't answer yet is not answered yet", () => {
    const { runner: r, drain } = runner()
    const run = events()
    // Next turn isn't covered by the line rules yet.
    r.run({ ...job(1), horizon: 'nextTurn' }, run.events)
    drain()
    expect(run.seen.answer).toBeUndefined()
    expect(run.seen.notAnsweredYet).toBe(true)
    expect(run.seen.error).toBe('')
  })

  it("passes a failed run's message and solver section to onError", () => {
    const { runner: r, drain } = runner()
    const run = events()
    // A node the record doesn't have: the run fails, with an empty section.
    r.run({ ...job(1), node: AFTER.nodes.length + 5 }, run.events)
    drain()
    expect(run.seen.answer).toBeUndefined()
    expect(run.seen.error).not.toBe('')
    expect(run.seen.solver).toEqual({ draws: [], harmless: [] })
  })

  it('says too big past the position cap, and tries nothing else', () => {
    const { runner: r, spawned, drain } = runner(1)
    const run = events()
    r.run(job(1), run.events)
    drain()
    expect(run.seen.tooBig).toBe(true)
    expect(run.seen.answer).toBeUndefined()
    expect(run.seen.error).toBe('')
    expect(spawned).toHaveLength(1)
  })

  it('makes a queued goal wait for the run before it', () => {
    const { runner: r, live, drain } = runner()
    const first = events()
    const second = events()
    r.run(job(1), first.events)
    r.run(job(2), second.events)
    expect(first.seen.started).toBe(true)
    expect(second.seen.started).toBe(false)
    live()[0].step()
    expect(first.seen.answer?.kind).toBe('odds')
    expect(second.seen.started).toBe(true)
    drain()
    expect(second.seen.answer?.kind).toBe('odds')
  })

  it('stops the worker on Cancel, then runs the next goal in a fresh one', () => {
    const { runner: r, spawned, drain } = runner()
    const cancelled = events()
    const next = events()
    const cancel = r.run(job(1), cancelled.events)
    r.run(job(2), next.events)
    const busy = spawned[0]
    cancel()
    expect(busy.terminated).toBe(true)
    expect(next.seen.started).toBe(true)
    drain()
    expect(cancelled.seen.answer).toBeUndefined()
    expect(next.seen.answer?.kind).toBe('odds')
    expect(spawned).toHaveLength(2)
  })
})
