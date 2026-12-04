// A stored Next turn goal (docs/replay-viewer.md, "The goal builder" and "A result"): Next turn
// is shelved until the line rules take it (M6a, docs/solver.md, "Scope"), so it opens, says
// Next turn and the passive opponent, and is marked "Not available yet" with no run. Runs are
// stubbed like Replay.goals.test.tsx. The record is the solver's tiny-deck game: your turn 1
// after the draw is its last node (9).
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import type { StudyGoal } from '../replay/study.ts'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const PASSIVE = 'If your opponent does nothing on their turn'

const goalAt = (id: number, horizon: StudyGoal['horizon']): StudyGoal => ({
  id,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon,
})

const seed = (goals: StudyGoal[]) =>
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({
      kind: 'study',
      study: { record: JSON.parse(tinyDeck), notes: [], goals },
    }),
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

const renderReplay = async () => {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
}

const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}
const cards = (sheet: HTMLElement) => within(sheet).queryAllByRole('article')
const click = (scope: HTMLElement, name: string) =>
  fireEvent.click(within(scope).getByRole('button', { name }))
describe('the builder horizon', () => {
  it('offers no horizon choice, and runs a new goal for this turn', async () => {
    seed([])
    await renderReplay()
    const sheet = openAnalysis()
    expect(within(sheet).queryByRole('combobox', { name: 'By when' })).toBeNull()
    expect(sheet).not.toHaveTextContent(PASSIVE)
    click(sheet, 'Find odds')
    expect(running()[0].job.horizon).toBe('thisTurn')
    expect(saved().goals).toMatchObject([{ node: 9, horizon: 'thisTurn' }])
  })

  it('Edit reopens a stored Next turn goal and keeps its Next turn, with no run', async () => {
    seed([goalAt(0, 'nextTurn')])
    await renderReplay()
    const sheet = openAnalysis()
    click(cards(sheet)[0], 'Edit')
    expect(within(sheet).queryByRole('combobox', { name: 'By when' })).toBeNull()
    expect(sheet).toHaveTextContent(PASSIVE)
    click(sheet, 'Find odds')
    expect(running()).toHaveLength(0)
    expect(saved().goals[0].horizon).toBe('nextTurn')
    expect(cards(sheet)[0]).toHaveTextContent('Not available yet')
  })
})

describe('a result', () => {
  it('says Next turn and that the opponent does nothing, with Next turn only', async () => {
    seed([goalAt(0, 'thisTurn'), goalAt(1, 'nextTurn')])
    await renderReplay()
    expect(running()).toHaveLength(1)
    answer({ kind: 'odds', odds: 0.25 })
    const [thisTurn, nextTurn] = cards(openAnalysis())
    expect(thisTurn).toHaveTextContent('This turn')
    expect(thisTurn).not.toHaveTextContent(PASSIVE)
    expect(thisTurn).toHaveTextContent('25%')
    expect(nextTurn).toHaveTextContent('Next turn')
    expect(nextTurn).toHaveTextContent(PASSIVE)
    expect(nextTurn).toHaveTextContent('Not available yet')
  })
})
