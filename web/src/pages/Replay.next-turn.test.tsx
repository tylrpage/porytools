// The Next turn horizon in the goal builder and on a result (docs/replay-viewer.md, "The goal
// builder" and "A result"), with the solver's runs stubbed like Replay.goals.test.tsx. The
// record is the solver's tiny-deck game: your turn 1 after the draw is its last node (9).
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
const byWhen = (scope: HTMLElement) =>
  within(scope).getByRole('combobox', { name: 'By when' }) as HTMLSelectElement

describe('the builder horizon', () => {
  it('is This turn by default, with no line about the opponent', async () => {
    seed([])
    await renderReplay()
    const sheet = openAnalysis()
    expect(byWhen(sheet).value).toBe('thisTurn')
    expect(sheet).not.toHaveTextContent(PASSIVE)
  })

  it('Next turn adds the line, and runs and saves the goal by next turn', async () => {
    seed([])
    await renderReplay()
    const sheet = openAnalysis()
    fireEvent.change(byWhen(sheet), { target: { value: 'nextTurn' } })
    expect(sheet).toHaveTextContent(PASSIVE)
    click(sheet, 'Find odds')
    expect(running()).toHaveLength(1)
    expect(running()[0].job.horizon).toBe('nextTurn')
    expect(saved().goals).toMatchObject([{ node: 9, horizon: 'nextTurn' }])
  })

  it('Edit reopens a Next turn goal at Next turn, and can change it back', async () => {
    seed([goalAt(0, 'nextTurn')])
    await renderReplay()
    answer({ kind: 'odds', odds: 0.5 })
    const sheet = openAnalysis()
    click(cards(sheet)[0], 'Edit')
    expect(byWhen(sheet).value).toBe('nextTurn')
    fireEvent.change(byWhen(sheet), { target: { value: 'thisTurn' } })
    click(sheet, 'Find odds')
    expect(running()[0].job.horizon).toBe('thisTurn')
    expect(saved().goals[0].horizon).toBe('thisTurn')
  })
})

describe('a result', () => {
  it('says Next turn and that the opponent does nothing, with Next turn only', async () => {
    seed([goalAt(0, 'thisTurn'), goalAt(1, 'nextTurn')])
    await renderReplay()
    answer({ kind: 'odds', odds: 0.25 })
    answer({ kind: 'odds', odds: 0.5 })
    const [thisTurn, nextTurn] = cards(openAnalysis())
    expect(thisTurn).toHaveTextContent('This turn')
    expect(thisTurn).not.toHaveTextContent(PASSIVE)
    expect(nextTurn).toHaveTextContent('Next turn')
    expect(nextTurn).toHaveTextContent(PASSIVE)
    expect(nextTurn).toHaveTextContent('50%')
  })
})
