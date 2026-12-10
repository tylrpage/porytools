// The thinning option on the Analysis tab (docs/solver.md, "The thinning option"): a dropdown in
// the goal builder, starting at "No thinning", whose level the new goal is stored and runs at;
// a dropdown on each goal that reruns it at the level picked (a stored goal without a level
// reads as "No thinning searches"); a note under the odds at the two lower levels; and the
// level in "Report issue". Runs are stubbed with a fake Worker.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalOdds } from '../game/types/GoalOdds.ts'
import { decodeStudy, type StudyGoal } from '../replay/study.ts'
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

const written: string[] = []

beforeEach(() => {
  FakeWorker.all = []
  written.length = 0
  localStorage.clear()
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal('navigator', {
    ...navigator,
    clipboard: {
      writeText: (text: string) => {
        written.push(text)
        return Promise.resolve()
      },
    },
  })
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

const SEARCHES_NOTE = 'No thinning searches'
const NONE_NOTE = 'No thinning'
/** The note under the odds (the dropdown's options hold the same words). */
const note = (sheet: HTMLElement) => sheet.querySelector('.thinning-note')?.textContent ?? null

describe('The thinning option', () => {
  it('the builder starts at "No thinning", and a goal added there runs at it', async () => {
    seed([])
    const sheet = await open()
    const builder = within(sheet).getByRole('form', { name: 'New goal' })
    expect(within(builder).getByRole('combobox', { name: 'Thinning' })).toHaveValue('none')
    fireEvent.click(within(builder).getByRole('button', { name: 'Find odds' }))
    await waitFor(() => expect(running().map((r) => r.job.thinning)).toEqual(['none']))
    expect(within(sheet).getByRole('combobox', { name: 'Thinning' })).toHaveValue('none')
  })

  it('a goal added at another level is stored and runs at it', async () => {
    seed([])
    const sheet = await open()
    const builder = within(sheet).getByRole('form', { name: 'New goal' })
    fireEvent.change(within(builder).getByRole('combobox', { name: 'Thinning' }), {
      target: { value: 'all' },
    })
    fireEvent.click(within(builder).getByRole('button', { name: 'Find odds' }))
    await waitFor(() => expect(running().map((r) => r.job.thinning)).toEqual(['all']))
    expect(within(sheet).getByRole('combobox', { name: 'Thinning' })).toHaveValue('all')
    const stored = JSON.parse(localStorage.getItem('porytools.replay.session') ?? '{}')
    expect(stored.study.goals.map((g: StudyGoal) => g.thinning)).toEqual(['all'])
  })

  it("the card's dropdown reruns the goal while it is running", async () => {
    seed([inHand])
    const sheet = await open()
    expect(running().map((r) => r.job.thinning)).toEqual(['noSearches'])
    fireEvent.change(within(sheet).getByRole('combobox', { name: 'Thinning' }), {
      target: { value: 'none' },
    })
    expect(running().map((r) => r.job.thinning)).toEqual(['none'])
    answer({ kind: 'odds', odds: 0.4 } as GoalOdds)
    expect(sheet).toHaveTextContent('40%')
  })

  it('a stored goal without a level defaults to "No thinning searches", runs at it and says so under the odds', async () => {
    seed([inHand])
    const sheet = await open()
    const level = within(sheet).getByRole('combobox', { name: 'Thinning' })
    expect(level).toHaveValue('noSearches')
    expect(running().map((r) => r.job.thinning)).toEqual(['noSearches'])
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    expect(note(sheet)).toBe(SEARCHES_NOTE)
  })

  it('the dropdown reruns the goal at the level picked, with a note that fits it', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    const level = within(sheet).getByRole('combobox', { name: 'Thinning' })

    fireEvent.change(level, { target: { value: 'all' } })
    expect(running().map((r) => r.job.thinning)).toEqual(['all'])
    answer({ kind: 'odds', odds: 0.6 } as GoalOdds)
    expect(sheet).toHaveTextContent('60%')
    expect(note(sheet)).toBeNull()

    fireEvent.change(level, { target: { value: 'none' } })
    expect(running().map((r) => r.job.thinning)).toEqual(['none'])
    answer({ kind: 'odds', odds: 0.4 } as GoalOdds)
    expect(sheet).toHaveTextContent('40%')
    expect(note(sheet)).toBe(NONE_NOTE)
  })

  it('a goal stored with a level runs at it', async () => {
    seed([{ ...inHand, thinning: 'all' }])
    const sheet = await open()
    expect(within(sheet).getByRole('combobox', { name: 'Thinning' })).toHaveValue('all')
    expect(running().map((r) => r.job.thinning)).toEqual(['all'])
  })

  it('"Report issue" carries the level, in the goal and in its Study', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    fireEvent.change(within(sheet).getByRole('combobox', { name: 'Thinning' }), {
      target: { value: 'none' },
    })
    answer({ kind: 'odds', odds: 0.4 } as GoalOdds)
    fireEvent.click(within(sheet).getByRole('button', { name: 'Report issue' }))
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    const json = JSON.parse(written[0])
    expect(json.goal.thinning).toBe('none')
    const decoded = decodeStudy(json.study)
    expect('study' in decoded && decoded.study.goals[0].thinning).toBe('none')
  })

  it('a report on a goal stored without a level names the default it ran at', async () => {
    seed([inHand])
    const sheet = await open()
    answer({ kind: 'odds', odds: 0.5 } as GoalOdds)
    fireEvent.click(within(sheet).getByRole('button', { name: 'Report issue' }))
    fireEvent.click(within(sheet).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    expect(JSON.parse(written[0]).goal.thinning).toBe('noSearches')
  })
})
