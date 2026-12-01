// The WASM build works from TypeScript: folds the Rust test fixtures and agrees with the
// generated types. (The Rust tests cover the fold itself.) Files load through Vite imports,
// since app code is type-checked without Node's types.
import { describe, expect, it } from 'vitest'
import { cardDataFor, loadSolver, type GameRecord } from './solver'
import wasmDataUrl from './wasm/porytools_solver_bg.wasm?inline'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import solverOpening from '../../../solver/tests/fixtures/solver-opening.json?raw'
import liveLog from '../../../solver/tests/fixtures/live/flead-nszoro.txt?raw'
import liveDeck from '../../../solver/tests/fixtures/live/flead-nszoro.deck.txt?raw'
import cardsJson from '../../public/data/cards.json?raw'
import testDecklists from '../../../data/test-decklists.json?raw'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { parseDecklist } from '../deck/parse.ts'
import { SAMPLES } from './samples.ts'

const fixtures = { 'ptcgl-game.json': liveGame, 'solver-opening.json': solverOpening }
const fixture = (name: keyof typeof fixtures) => JSON.parse(fixtures[name]) as GameRecord
const wasmBytes = () =>
  Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) => c.charCodeAt(0))

describe('solver (WASM)', () => {
  it('folds the PTCG Live game to its end', async () => {
    const solver = await loadSolver(wasmBytes())
    const record = fixture('ptcgl-game.json')
    expect(solver.check(record)).toEqual([])
    const end = solver.fold(record)
    expect(end.result).toEqual({ winner: 1, reason: 'noPokemon' })
    expect(end.turn).toBe(6)
    expect(end.players[1].active?.stack).toEqual([1015, 1024, 1020])
    // Mid-game: after your turn 1.
    expect(solver.fold(record, 13).players[0].bench[0].attached).toEqual([14])
  })

  it('projects an all-seeing record', async () => {
    const solver = await loadSolver(wasmBytes())
    const mine = solver.project(fixture('solver-opening.json'), 0)
    expect(mine.viewpoint).toBe(0)
    const prizes = solver.fold(mine).players[0].prizes
    expect(prizes).toHaveLength(6)
  })

  it('checks and folds every replay Sample, at every node', async () => {
    const solver = await loadSolver(wasmBytes())
    for (const sample of SAMPLES) {
      const record = JSON.parse(sample.json) as GameRecord
      expect(solver.check(record), sample.name).toEqual([])
      record.nodes.forEach((_, i) => solver.fold(record, i))
    }
  })

  it('reports bad records', async () => {
    const solver = await loadSolver(wasmBytes())
    const record = fixture('solver-opening.json')
    expect(() => solver.fold({ ...record, version: 99 })).toThrow(/newer/)
    const broken = structuredClone(record)
    broken.nodes[1].action.changes = []
    expect(solver.check(broken)[0]).toMatchObject({
      node: 2,
      message: expect.stringMatching(/not a live instance/),
    })
  })
})

describe('Live log import (WASM)', () => {
  it('imports the fixture log with only the cards it names', async () => {
    const solver = await loadSolver(wasmBytes())
    const db = new CardDb(JSON.parse(cardsJson) as CardData)
    const decklist = parseDecklist(liveDeck, db).lines.map(
      (l) => [l.printId, l.count] as [string, number],
    )
    expect(solver.isLiveLog(liveLog)).toBe(true)
    expect(solver.isLiveLog(liveGame)).toBe(false)
    // With the list as played, the log proves everything.
    const done = solver.importLive(liveLog, db, { decklist, prizes: [], answers: [], played: [] })
    expect(done.stop).toBeUndefined()
    expect(done.questions).toEqual([])
    expect(solver.check(done.record)).toEqual([])
    expect(solver.fold(done.record).result).toEqual({ winner: 0, reason: 'concede' })

    // Two Applin cards with different text: the log can't tell them apart.
    const twoApplin = parseDecklist(
      liveDeck.replace('4 Applin PRE 9', '3 Applin PRE 9\n1 Applin TWM 126'),
      db,
    ).lines.map((l) => [l.printId, l.count] as [string, number])
    const asked = solver.importLive(liveLog, db, {
      decklist: twoApplin,
      prizes: [],
      answers: [],
      played: [],
    })
    expect(asked.questions.length).toBeGreaterThan(0)
    expect(new Set(asked.questions.map((q) => q.prompt))).toEqual(new Set(['Which Applin was it?']))
    const answers = asked.questions.map((q) => ({ key: q.key, pick: q.current }))
    const settled = solver.importLive(liveLog, db, {
      decklist: twoApplin,
      prizes: [],
      answers,
      played: [],
    })
    expect(settled.questions).toEqual([])
    expect(solver.check(settled.record)).toEqual([])
  })
})

describe('new game from your decklist (WASM)', () => {
  it('makes node 0 of a new game from your view, which passes check', async () => {
    const solver = await loadSolver(wasmBytes())
    const db = new CardDb(JSON.parse(cardsJson) as CardData)
    // A real tournament list (internal test set; nothing from it is published).
    const lists = (JSON.parse(testDecklists) as { lists: Record<string, string[]> }).lists
    const decklist = parseDecklist(Object.values(lists)[0].join('\n'), db).lines.map(
      (l) => [l.printId, l.count] as [string, number],
    )
    const record = solver.newGame(db, decklist)
    expect(record.viewpoint).toBe(0)
    expect(record.nodes).toEqual([])
    expect(record.players[0].decklist).toEqual(decklist)
    expect(record.players[1].decklist).toBeFalsy()
    expect(solver.check(record)).toEqual([])
    const start = solver.fold(record)
    // Your 60 cards on your deck's pile; the passive opponent's 60 unknown.
    expect(start.players[0].deck.count).toBe(60)
    expect(start.players[0].deck.contents).toEqual(decklist)
    expect(start.players[1].deck.count).toBe(60)
    expect(start.players[1].deck.contents).toBeFalsy()
    for (const p of start.players) {
      expect(p.hand).toEqual([])
      expect(p.prizes).toEqual([])
      expect(p.active).toBeFalsy()
    }
  })
})

describe('card data for the WASM', () => {
  it('brings the Stage 1 a Stage 2 evolves from, so Rare Candy works without it', () => {
    const db = new CardDb(JSON.parse(cardsJson) as CardData)
    // Abra, Alakazam and Rare Candy, no Kadabra.
    const names = cardDataFor(
      db,
      [
        ['MEG-54', 4],
        ['MEG-56', 3],
        ['MEG-125', 4],
      ],
      '',
    ).map((c) => c.name)
    expect(new Set(names)).toEqual(new Set(['Abra', 'Kadabra', 'Alakazam', 'Rare Candy']))
  })
})
