// Goals kept in the Study (docs/replay-viewer.md, "Running" and "Goals and notes"), with the
// solver's runs stubbed like Replay.analysis.test.tsx. The record is the solver's tiny-deck
// game: your turn 1 after the draw is its last node (9); the start is node 0.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import { decodeStudy, encodeStudy, type StudyGoal } from '../replay/study.ts'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const LUCARIO = 'card:ASC-113'
const goalAt = (id: number, node: number | null, atLeast = 1, note?: string): StudyGoal => ({
  id,
  node,
  rows: [[{ part: 'inHand', key: LUCARIO, atLeast }]],
  horizon: 'thisTurn',
  ...(note === undefined ? {} : { note }),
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

const press = (key: string) =>
  fireEvent.keyDown(screen.getByRole('slider', { name: 'Action' }), { key })

const renderReplay = async (at: 'Home' | 'End' = 'End') => {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  await screen.findByRole('slider', { name: 'Action' })
  press(at)
}

const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}
const cards = (sheet: HTMLElement) => within(sheet).queryAllByRole('article')
const click = (scope: HTMLElement, name: string) =>
  fireEvent.click(within(scope).getByRole('button', { name }))

describe('goals in the Study code', () => {
  it('comes back from Copy Study: every goal at its node', () => {
    const goals = [goalAt(0, null), goalAt(1, 9, 2, 'Keep the Ball')]
    const decoded = decodeStudy(encodeStudy({ record: JSON.parse(tinyDeck), notes: [], goals }))
    expect('study' in decoded && decoded.study.goals).toEqual(goals)
  })
})

describe('rerun on reach', () => {
  it('runs a goal only when its node is shown, and keeps the result after', async () => {
    seed([goalAt(0, 9)])
    await renderReplay('Home')
    expect(running()).toHaveLength(0)
    press('End')
    expect(running()).toHaveLength(1)
    expect(JSON.parse(running()[0].job.goal)).toMatchObject({ part: 'inHand', atLeast: 1 })
    answer({ kind: 'odds', odds: 0.5 })
    // Away and back: the result stays, nothing runs again.
    press('ArrowLeft')
    press('End')
    expect(running()).toHaveLength(0)
    const sheet = openAnalysis()
    expect(cards(sheet)[0]).toHaveTextContent('At least 1 Mega Lucario ex in hand')
    expect(cards(sheet)[0]).toHaveTextContent('50%')
  })

  it('does not run a goal of another node while elsewhere', async () => {
    seed([goalAt(0, 9), goalAt(1, 8)])
    await renderReplay()
    expect(running()).toHaveLength(1)
  })
})

describe('Edit and Delete', () => {
  it('Edit reopens the builder, replaces the goal in place and reruns, keeping the note', async () => {
    seed([goalAt(0, 9, 1, 'Keep the Ball'), goalAt(1, 9, 2)])
    await renderReplay()
    answer({ kind: 'odds', odds: 0.5 })
    answer({ kind: 'odds', odds: 0.25 })
    const sheet = openAnalysis()
    click(cards(sheet)[0], 'Edit')
    // The builder holds the goal's rows.
    const how = within(sheet).getByRole('combobox', { name: 'How many' }) as HTMLSelectElement
    expect(how.value).toBe('1')
    expect(within(sheet).getByRole('form', { name: 'Edit goal' })).toBeInTheDocument()
    fireEvent.change(how, { target: { value: '2' } })
    click(sheet, 'Find odds')
    expect(running()).toHaveLength(1)
    expect(JSON.parse(running()[0].job.goal)).toMatchObject({ atLeast: 2 })
    const [first, second] = cards(sheet)
    expect(first).toHaveTextContent('At least 2 Mega Lucario ex in hand')
    expect(first).toHaveTextContent('Keep the Ball')
    expect(first).toHaveTextContent('Finding odds')
    expect(second).toHaveTextContent('25%')
    expect(
      saved().goals.map((g) => [(g.rows[0][0] as { atLeast: number }).atLeast, g.note]),
    ).toEqual([
      [2, 'Keep the Ball'],
      [2, undefined],
    ])
  })

  it('Delete removes a goal at once when it has no note', async () => {
    seed([goalAt(0, 9)])
    await renderReplay()
    answer({ kind: 'odds', odds: 0.5 })
    const sheet = openAnalysis()
    click(cards(sheet)[0], 'Delete')
    expect(cards(sheet)).toHaveLength(0)
    expect(screen.queryByRole('dialog', { name: 'Delete goal' })).toBeNull()
    expect(saved().goals).toEqual([])
  })

  it('Delete asks first when the goal has a note', async () => {
    seed([goalAt(0, 9, 1, 'Keep the Ball')])
    await renderReplay()
    const sheet = openAnalysis()
    click(cards(sheet)[0], 'Delete')
    const ask = screen.getByRole('dialog', { name: 'Delete goal' })
    click(ask, 'Cancel')
    expect(cards(sheet)).toHaveLength(1)
    click(cards(sheet)[0], 'Delete')
    click(screen.getByRole('dialog', { name: 'Delete goal' }), 'Delete')
    expect(cards(sheet)).toHaveLength(0)
    expect(saved().goals).toEqual([])
  })

  it('writes and deletes a goal note on its card', async () => {
    seed([goalAt(0, 9)])
    await renderReplay()
    const sheet = openAnalysis()
    click(cards(sheet)[0], 'Add note')
    fireEvent.change(within(sheet).getByRole('textbox', { name: 'Note' }), {
      target: { value: 'Needs a Ball' },
    })
    click(sheet, 'Save note')
    expect(cards(sheet)[0]).toHaveTextContent('Needs a Ball')
    expect(saved().goals[0].note).toBe('Needs a Ball')
    click(cards(sheet)[0], 'Delete note')
    expect(saved().goals[0].note).toBeUndefined()
  })

  it('adding a goal saves its rows in the Study', async () => {
    seed([])
    await renderReplay()
    const sheet = openAnalysis()
    click(sheet, 'Find odds')
    expect(saved().goals).toMatchObject([{ node: 9, horizon: 'thisTurn' }])
    expect(saved().goals[0].rows[0][0]).toMatchObject({ part: 'inHand', atLeast: 1 })
  })
})

describe('markers, icons and more goals', () => {
  it('marks the log, and the log icon opens Analysis there', async () => {
    seed([goalAt(0, 9)])
    await renderReplay('Home')
    expect(running()).toHaveLength(0)
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    fireEvent.click(
      within(log).getByRole('button', { name: /^Has a goal: At least 1 Mega Lucario ex/ }),
    )
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })
    expect(cards(sheet)[0]).toHaveTextContent('At least 1 Mega Lucario ex in hand')
    expect(running()).toHaveLength(1)
  })

  it('shows a goal marker on the timeline', async () => {
    seed([goalAt(0, 9)])
    await renderReplay()
    expect(document.querySelectorAll('.tl-mark.goal')).toHaveLength(1)
  })

  it('lists the other goals, and jumps to one', async () => {
    seed([goalAt(0, 9), goalAt(1, null, 2), goalAt(2, 8, 3)])
    await renderReplay()
    const sheet = openAnalysis()
    expect(sheet).toHaveTextContent('2 more goals in this Study')
    fireEvent.click(within(sheet).getByRole('button', { name: /^Start: At least 2/ }))
    expect(screen.getByRole('slider', { name: 'Action' })).toHaveValue('0')
  })
})

describe('the first tab (wide view)', () => {
  beforeEach(() => {
    vi.stubGlobal('matchMedia', () => ({
      matches: true,
      addEventListener() {},
      removeEventListener() {},
    }))
  })
  const selected = () =>
    screen.getAllByRole('tab').find((t) => t.getAttribute('aria-selected') === 'true')!.textContent

  it('is Log for a Study with no goals', async () => {
    seed([])
    await renderReplay()
    expect(selected()).toBe('Log')
  })

  it('is Analysis for a Study with a goal at its first node', async () => {
    seed([goalAt(0, null)])
    await renderReplay()
    expect(selected()).toBe('Analysis')
  })

  it('stays Log for goals only further on', async () => {
    seed([goalAt(0, 9)])
    await renderReplay()
    expect(selected()).toBe('Log')
  })

  it('then follows the remembered pick', async () => {
    seed([goalAt(0, null)])
    localStorage.setItem('porytools.replay.tab', 'log')
    await renderReplay()
    expect(selected()).toBe('Log')
  })

  it('switches to Analysis from a log icon without changing the remembered pick', async () => {
    seed([goalAt(0, 9)])
    await renderReplay('Home')
    fireEvent.click(screen.getByRole('button', { name: /^Has a goal/ }))
    expect(selected()).toBe('Analysis')
    expect(localStorage.getItem('porytools.replay.tab')).toBeNull()
  })
})
