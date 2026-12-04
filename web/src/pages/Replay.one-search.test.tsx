// One search a goal (docs/replay-viewer.md, "Running" and "A result"): a goal past the position
// cap reads "Too big for now", and a goal of a kind this version can't answer is marked "Not
// available yet" and runs nothing. Runs are stubbed: a fake Worker takes each run and the test
// answers it.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import {
  answer,
  beforeFirstSearch,
  FakeWorker,
  running,
  tooBig,
} from '../game/fakeAnalysisWorker.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalOdds } from '../game/types/GoalOdds.ts'
import type { StudyGoal } from '../replay/study.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const seed = (goals: StudyGoal[]) =>
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(tinyDeck), notes: [], goals } }),
  )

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

afterEach(() => {
  vi.unstubAllGlobals()
})

const inHand: StudyGoal = {
  id: 0,
  node: 9,
  rows: [[{ part: 'inHand', key: 'card:ASC-113', atLeast: 1 }]],
  horizon: 'thisTurn',
}

async function open() {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  const slider = await screen.findByRole('slider', { name: 'Action' })
  fireEvent.keyDown(slider, { key: 'End' })
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}

describe('one search a goal', () => {
  it('reads "Too big for now" past the position cap, and tries nothing else', async () => {
    seed([inHand])
    const sheet = await open()
    expect(running()).toHaveLength(1)
    tooBig()
    expect(sheet).toHaveTextContent('Too big for now')
    expect(sheet.querySelector('.goal-odds')).toBeNull()
    expect(running()).toHaveLength(0)
    expect(sheet).not.toHaveTextContent(/about/i)
  })

  it('shows an exact answer as a whole percent', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.4567 } as GoalOdds)
    expect(sheet.querySelector('.goal-odds')).toHaveTextContent(/^46%$/)
  })
})

describe('the goal builder', () => {
  it('offers In hand only', async () => {
    seed([])
    const sheet = await open()
    const part = within(sheet).getByRole('combobox', { name: 'Part' })
    expect(
      within(part)
        .getAllByRole('option')
        .map((o) => o.textContent),
    ).toEqual(['In hand'])
  })
})

describe('a goal this version can not answer', () => {
  const inPlay: StudyGoal = {
    id: 1,
    node: 9,
    rows: [[{ part: 'inPlay', key: 'card:ASC-113', atLeast: 1, where: 'inPlay' }]],
    horizon: 'thisTurn',
  }
  const nextTurn: StudyGoal = { ...inHand, id: 2, horizon: 'nextTurn' }

  it('opens marked "Not available yet" and runs nothing', async () => {
    seed([inPlay, nextTurn])
    const sheet = await open()
    const cards = within(sheet).getAllByRole('article')
    expect(cards).toHaveLength(2)
    for (const card of cards) expect(card).toHaveTextContent('Not available yet')
    expect(running()).toHaveLength(0)
    expect(sheet).not.toHaveTextContent('Waiting')
  })

  it('still runs the goals beside it', async () => {
    seed([inPlay, inHand])
    const sheet = await open()
    expect(running()).toHaveLength(1)
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    expect(within(sheet).getAllByRole('article')[1]).toHaveTextContent('50%')
  })
})

describe("the line rules' answer", () => {
  it('reads "Not available yet: before your first deck search" there, with no feedback button', async () => {
    seed([inHand])
    const sheet = await open()
    beforeFirstSearch()
    expect(sheet).toHaveTextContent('Not available yet: before your first deck search')
    expect(sheet.querySelector('.goal-odds')).toBeNull()
    expect(within(sheet).queryByRole('button', { name: 'Know a better line?' })).toBeNull()
  })

  it('shows the number with "Best line porytools found", the outs and Not considered', async () => {
    seed([inHand])
    const sheet = await open()
    answer({
      kind: 'odds',
      odds: 1,
      outs: { outs: [{ print: 'POR-81', kind: 'search', supported: true }], needed: [] },
      notConsidered: ['MEG-131'],
    } as unknown as GoalAnswer)
    expect(sheet.querySelector('.goal-odds')).toHaveTextContent(/^100%$/)
    expect(sheet).toHaveTextContent('Best line porytools found')
    // Each a collapsed line of its own.
    const details = [...sheet.querySelectorAll('details.goal-more')]
    expect(details.map((d) => d.querySelector('summary')!.textContent)).toEqual([
      'Outs (1)',
      'Not considered (1)',
    ])
    expect(details.every((d) => !(d as HTMLDetailsElement).open)).toBe(true)
    expect(details[0]).toHaveTextContent('Poké Pad')
    expect(details[1]).toHaveTextContent('Cards porytools never plays here: Ultra Ball')
  })
})
