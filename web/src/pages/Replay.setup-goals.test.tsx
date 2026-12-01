// Setup goals in the goal builder and on a result (docs/replay-viewer.md, "The goal builder"
// and "A result"): at node 0 of a new game, By your turn 1 / 2 and Going first / second per
// goal; at an import's setup node, the horizon only, going first or second as the record says.
// The solver's runs are stubbed like Replay.goals.test.tsx.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver, type GameRecord, type Solver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import type { StudyGoal } from '../replay/study.ts'
import liveGame from '../../../solver/tests/fixtures/ptcgl-game.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

let solver: Solver
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  solver = await loadSolver(bytes)
})

const PASSIVE = 'If your opponent does nothing on their turn'

/** Node 0 of a new game: 4 Makuhita and 56 Basic Fighting Energy. */
const newGame = () =>
  solver.newGame(new CardDb(JSON.parse(cardsJson) as CardData), [
    ['MEG-72', 4],
    ['MEE-14', 56],
  ])

const seed = (record: GameRecord, goals: StudyGoal[] = []) =>
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record, notes: [], goals } }),
  )
const saved = () =>
  JSON.parse(localStorage.getItem('porytools.replay.session')!).study as {
    goals: StudyGoal[]
  }

beforeEach(() => {
  FakeWorker.all = []
  localStorage.clear()
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson),
    ),
  )
})
afterEach(() => vi.unstubAllGlobals())

/** Opens the replay at position `at` (0: the start). */
const renderAt = async (at: number) => {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'Home' })
  for (let i = 0; i < at; i++) fireEvent.keyDown(slider, { key: 'ArrowRight' })
}

const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}
const cards = (sheet: HTMLElement) => within(sheet).queryAllByRole('article')
const combo = (scope: HTMLElement, name: string) =>
  within(scope).queryByRole('combobox', { name }) as HTMLSelectElement | null
const options = (select: HTMLSelectElement) =>
  within(select)
    .getAllByRole('option')
    .map((o) => o.textContent)

describe('at node 0 of a new game', () => {
  it('offers By your turn 1 or 2 and going first or second, and runs and saves them', async () => {
    seed(newGame())
    await renderAt(0)
    const sheet = openAnalysis()
    const byWhen = combo(sheet, 'By when')!
    expect(options(byWhen)).toEqual(['By your turn 1', 'By your turn 2'])
    expect(byWhen.value).toBe('yourTurn1')
    const going = combo(sheet, 'Going')!
    expect(options(going)).toEqual(['Going first', 'Going second'])
    // By your turn 1 going first: no opponent's turn before it.
    expect(sheet).not.toHaveTextContent(PASSIVE)
    fireEvent.change(byWhen, { target: { value: 'yourTurn2' } })
    fireEvent.change(going, { target: { value: 'second' } })
    expect(sheet).toHaveTextContent(PASSIVE)
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    expect(running()).toHaveLength(1)
    expect(running()[0].job).toMatchObject({ horizon: 'yourTurn2', going: 'second' })
    expect(saved().goals).toMatchObject([{ node: null, horizon: 'yourTurn2', going: 'second' }])
  })

  it('says the horizon in words on each result, so one Study compares both', async () => {
    const goal = (id: number, going: 'first' | 'second'): StudyGoal => ({
      id,
      node: null,
      rows: [[{ part: 'inHand', key: 'card:MEG-72', atLeast: 2 }]],
      horizon: 'yourTurn2',
      going,
    })
    seed(newGame(), [goal(0, 'first'), goal(1, 'second')])
    await renderAt(0)
    expect(running()[0].job).toMatchObject({ horizon: 'yourTurn2', going: 'first' })
    answer({ kind: 'odds', odds: 0.25 })
    answer({ kind: 'odds', odds: 0.5 })
    const [first, second] = cards(openAnalysis())
    expect(first).toHaveTextContent('By your turn 2, going first')
    expect(second).toHaveTextContent('By your turn 2, going second')
    expect(second).toHaveTextContent('50%')
  })
})

describe("at an import's setup node", () => {
  it('offers the setup horizons but not going first or second: the record says', async () => {
    // You went first. Position 4: after your opening hand.
    seed(JSON.parse(liveGame) as GameRecord)
    await renderAt(4)
    const sheet = openAnalysis()
    expect(options(combo(sheet, 'By when')!)).toEqual(['By your turn 1', 'By your turn 2'])
    expect(combo(sheet, 'Going')).toBeNull()
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    expect(running()[0].job.horizon).toBe('yourTurn1')
    expect(running()[0].job.going).toBeUndefined()
    answer({ kind: 'odds', odds: 0.5 })
    expect(cards(sheet)[0]).toHaveTextContent('By your turn 1, going first')
    expect(saved().goals[0]).not.toHaveProperty('going')
  })
})
