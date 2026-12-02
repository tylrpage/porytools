// The analysis runner over many workers (M6 16): stand-in workers that run the real WASM, one
// message at a time as the test lets them. The pool gives one worker's answer, Cancel stops
// every worker of a run, and a queued goal waits for the whole pool.
import { afterEach, beforeAll, beforeEach, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import {
  answerMessage,
  BUDGET,
  ESTIMATES,
  createAnalysisRunner,
  type AnalysisMessage,
  type AnalysisReply,
  type OddsJob,
  type RunEvents,
  type WorkerLike,
} from './analysis.ts'
import { cardDataFor, loadSolver } from './solver.ts'
import type { GoalAnswer } from './types/GoalAnswer'
import * as wasm from './wasm/porytools_solver.js'
import wasmDataUrl from './wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'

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
      reply = { id: m.id, json: answerMessage(m) }
    } catch (e) {
      reply = { id: m.id, error: (e as Error).message }
    }
    this.onmessage?.({ data: reply })
    return true
  }
}

function pool(workers: number) {
  const spawned: StandIn[] = []
  const runner = createAnalysisRunner(() => {
    const w = new StandIn()
    spawned.push(w)
    return w
  }, workers)
  const live = () => spawned.filter((w) => !w.terminated)
  /** Each live worker answers in turn until none has a message left. */
  const drain = () => {
    while (live().some((w) => w.inbox.length > 0)) for (const w of live()) w.step()
  }
  return { runner, spawned, live, drain }
}

/** Records a run's events. */
function events() {
  const seen = { started: false, answer: undefined as GoalAnswer | undefined, error: '' }
  const events: RunEvents = {
    onStart: () => (seen.started = true),
    onDone: (a) => (seen.answer = a),
    onError: (e) => (seen.error = e),
  }
  return { seen, events }
}

// One Lillie's Determination in a small deck, from node 0 by your turn 1 going second: the
// opening hand and the turn's draws give the split plenty of subproblems.
const DECK: [string, number][] = [
  ['MEG-72', 3], // Makuhita
  ['MEG-73', 2], // Hariyama
  ['MEG-119', 1], // Lillie's Determination
  ['MEE-14', 14], // Fighting Energy
]

function job(atLeast: number): OddsJob {
  const cards = JSON.stringify(cardDataFor(db, DECK, ''))
  return {
    record: wasm.new_game(cards, JSON.stringify(DECK)),
    node: undefined,
    goal: JSON.stringify({ part: 'inHand', cards: { names: ['Hariyama'] }, atLeast }),
    horizon: 'yourTurn1',
    cards,
    going: 'second',
  }
}

describe('the analysis runner over many workers', () => {
  // These goals are small: past a first search of 1 position, they split.
  const budget = { ...BUDGET }
  beforeEach(() => Object.assign(BUDGET, budget, { first: 1 }))
  afterEach(() => Object.assign(BUDGET, budget))

  it('answers a small goal in one search, with no split', () => {
    Object.assign(BUDGET, budget)
    const { runner, spawned, drain } = pool(4)
    const run = events()
    runner.run(job(1), run.events)
    drain()
    expect(run.seen.answer?.kind).toBe('odds')
    expect(spawned).toHaveLength(1)
  })

  it('past the cap, estimates instead: "About", the same from many workers as from one', () => {
    // Every exact try and every estimate but the last over the cap.
    const tiny = { leaf: 1, total: 1 }
    Object.assign(BUDGET, { first: 1, exact: tiny, estimate: tiny })
    // Every draw estimated, on this small deck.
    const estimates = ESTIMATES.splice(0, ESTIMATES.length, { above: 2, samples: 8 })
    const one = pool(1)
    const alone = events()
    one.runner.run(job(1), alone.events)
    one.drain()
    const answer = alone.seen.answer
    expect(answer?.kind === 'odds' && answer.margin).toBeGreaterThan(0)

    const many = pool(4)
    const split = events()
    many.runner.run(job(1), split.events)
    many.drain()
    expect(split.seen.error).toBe('')
    expect(split.seen.answer).toEqual(answer)
    ESTIMATES.splice(0, ESTIMATES.length, ...estimates)
  })

  it('gives the same odds and line tree as one worker', () => {
    const one = pool(1)
    const alone = events()
    one.runner.run(job(1), alone.events)
    one.drain()
    expect(alone.seen.answer?.kind).toBe('odds')

    const many = pool(4)
    const split = events()
    many.runner.run(job(1), split.events)
    many.drain()
    expect(split.seen.error).toBe('')
    expect(split.seen.answer).toEqual(alone.seen.answer)
    expect(many.spawned).toHaveLength(4)
  })

  it('makes a queued goal wait for the whole pool', () => {
    const { runner, live, drain } = pool(4)
    const first = events()
    const second = events()
    runner.run(job(1), first.events)
    runner.run(job(2), second.events)
    expect(first.seen.started).toBe(true)
    expect(second.seen.started).toBe(false)
    // The first search past its cap, the split, then a subproblem on each worker: all four
    // busy with the first goal.
    live()[0].step()
    live()[0].step()
    expect(live().filter((w) => w.inbox.length > 0)).toHaveLength(4)
    expect(second.seen.started).toBe(false)
    drain()
    expect(first.seen.answer?.kind).toBe('odds')
    expect(second.seen.answer?.kind).toBe('odds')
  })

  it('stops every worker on Cancel, then runs the next goal', () => {
    const { runner, spawned, live, drain } = pool(4)
    const cancelled = events()
    const next = events()
    const cancel = runner.run(job(1), cancelled.events)
    runner.run(job(2), next.events)
    // The first search past its cap, then the split.
    live()[0].step()
    live()[0].step()
    const busy = live()
    expect(busy).toHaveLength(4)
    cancel()
    expect(busy.every((w) => w.terminated)).toBe(true)
    expect(next.seen.started).toBe(true)
    drain()
    expect(cancelled.seen.answer).toBeUndefined()
    expect(next.seen.answer?.kind).toBe('odds')
    expect(spawned.length).toBe(8)

    const alone = pool(1)
    const one = events()
    alone.runner.run(job(2), one.events)
    alone.drain()
    expect(next.seen.answer).toEqual(one.seen.answer)
  })
})
