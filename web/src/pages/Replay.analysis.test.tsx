// The Analysis tab on /replay (docs/replay-viewer.md, "The Analysis tab" to "A result"),
// with the solver's runs stubbed: a fake Worker takes each run and the test answers it. The
// record is the solver's tiny-deck test game at your turn 1, after the draw (all-seeing,
// against the passive opponent). Real card data; a file of its own, since it loads once.
import { act, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running, share } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { CardSupportData } from '../game/types/CardSupportData.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

/** The support data (loaded once per file, the first time Analysis opens). */
const support: CardSupportData = {
  version: 1,
  cards: {
    'MEG-73': { unsupported: ['Heave-Ho Catcher'] }, // Hariyama
    '30C-126': { unsupported: [] }, // Poké Pad
    'ASC-112': { review: 'draft' }, // Riolu
    'MEG-72': { review: 'verified' }, // Makuhita
  },
}

beforeEach(() => {
  FakeWorker.all = []
  localStorage.clear()
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(tinyDeck), notes: [] } }),
  )
  vi.stubGlobal('Worker', FakeWorker)
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? JSON.stringify(support) : cardsJson),
    ),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

/** A key on the timeline's slider (its own handler, not the page's, which is added after the
 *  first render). */
const press = (key: string) =>
  fireEvent.keyDown(screen.getByRole('slider', { name: 'Action' }), { key })

const renderReplay = async () => {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  await screen.findByRole('slider', { name: 'Action' })
  // Your turn 1, after the draw.
  press('End')
}

/** The Analysis sheet, opened from its bottom button (the test window is narrow). */
const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}

/** Sets the builder's one row to at least `n` of a card or group, and finds its odds. */
function findOdds(sheet: HTMLElement, card: string, n = 1) {
  const select = within(sheet).getAllByRole('combobox', { name: 'Card or group' }).at(-1)!
  const option = within(select).getByRole('option', { name: card }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.change(within(sheet).getAllByRole('combobox', { name: 'How many' }).at(-1)!, {
    target: { value: String(n) },
  })
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
}

const goalCards = (sheet: HTMLElement) => within(sheet).queryAllByRole('article')

describe('the Analysis tab', () => {
  it('opens as a sheet like the log, with the builder ready when there are no goals', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    expect(sheet).toHaveTextContent('Ask how likely you were to reach a goal from here, and how.')
    expect(within(sheet).getByRole('combobox', { name: 'Card or group' })).toBeInTheDocument()
    expect(within(sheet).queryByRole('combobox', { name: 'By when' })).toBeNull()
    expect(within(sheet).getByRole('button', { name: 'Find odds' })).toBeInTheDocument()
    fireEvent.click(within(sheet).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog', { name: 'Analysis' })).toBeNull()
  })

  it('runs a goal in a worker, then shows it in words with its odds', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    findOdds(sheet, 'Mega Lucario ex')

    const [run] = running()
    expect(run.job.node).toBe(9)
    expect(JSON.parse(run.job.record)).toEqual(JSON.parse(tinyDeck))
    const goal = JSON.parse(run.job.goal)
    expect(goal).toMatchObject({ part: 'inHand', atLeast: 1 })
    expect(goal.cards.prints).toContain('MEG-77')
    // The card data covers the record's cards.
    const names = (JSON.parse(run.job.cards) as { name: string }[]).map((c) => c.name)
    expect(names).toEqual(expect.arrayContaining(['Mega Lucario ex', 'Poké Pad', 'Riolu']))

    const [card] = goalCards(sheet)
    expect(card).toHaveTextContent('At least 1 Mega Lucario ex in hand')
    expect(card).toHaveTextContent('This turn')
    expect(card).toHaveTextContent(/Finding odds…\s*0s/)
    expect(within(card).getByRole('button', { name: 'Cancel' })).toBeInTheDocument()
    // The builder closes; Add a goal reopens it.
    expect(within(sheet).queryByRole('button', { name: 'Find odds' })).toBeNull()
    expect(within(sheet).getByRole('button', { name: 'Add a goal' })).toBeInTheDocument()

    answer({ kind: 'odds', odds: 13 / 28 })
    expect(card).toHaveTextContent('46%')
    expect(card).not.toHaveTextContent('Finding odds')
    expect(within(card).queryByRole('button', { name: 'Cancel' })).toBeNull()
  })

  it.each([
    [0.003, '<1%'],
    [0.5, '50%'],
    [0.997, '>99%'],
    [0, '0%'],
    [1, '100%'],
  ])('shows odds of %s as %s', async (odds, shown) => {
    await renderReplay()
    const sheet = openAnalysis()
    findOdds(sheet, 'Mega Lucario ex')
    answer({ kind: 'odds', odds })
    expect(within(goalCards(sheet)[0]).getByText(shown, { selector: '.goal-odds' })).toBeVisible()
  })

  it('says a goal that already holds is already true, with no number', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    findOdds(sheet, 'Hariyama', 2)
    answer({ kind: 'alreadyTrue' })
    const [card] = goalCards(sheet)
    expect(card).toHaveTextContent('Already true here')
    expect(card).not.toHaveTextContent('%')
  })

  it('counts the seconds while a run goes on', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      await renderReplay()
      const sheet = openAnalysis()
      findOdds(sheet, 'Mega Lucario ex')
      act(() => vi.advanceTimersByTime(3000))
      expect(goalCards(sheet)[0]).toHaveTextContent(/Finding odds…\s*3s/)
    } finally {
      vi.useRealTimers()
    }
  })

  it('shows the estimated time left once the share finished means something, until the answer', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    try {
      await renderReplay()
      const sheet = openAnalysis()
      findOdds(sheet, 'Mega Lucario ex')
      const card = () => goalCards(sheet)[0]
      // 2% done after 2 s: too little to say.
      act(() => vi.advanceTimersByTime(2000))
      share(0.02)
      expect(card()).not.toHaveTextContent(/left/)
      // 10% after 3 s: about 30 s in all, 27 s left, rounded.
      act(() => vi.advanceTimersByTime(1000))
      share(0.1)
      expect(card()).toHaveTextContent('about 25 s left')
      expect(within(card()).getByRole('button', { name: 'Cancel' })).toBeInTheDocument()
      // It counts down between reports, and sharpens with each.
      act(() => vi.advanceTimersByTime(10_000))
      expect(card()).toHaveTextContent('about 15 s left')
      share(0.8)
      expect(card()).toHaveTextContent('a few seconds left')
      // No progress bar and no partial number.
      expect(within(card()).queryByRole('progressbar')).toBeNull()
      expect(card()).not.toHaveTextContent('%')
      answer({ kind: 'odds', odds: 0.5 })
      expect(card()).toHaveTextContent('50%')
      expect(card()).not.toHaveTextContent(/left/)
    } finally {
      vi.useRealTimers()
    }
  })

  it('runs goals one after the other; Cancel stops the one running', async () => {
    await renderReplay()
    let sheet = openAnalysis()
    findOdds(sheet, 'Mega Lucario ex')
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    findOdds(sheet, 'Riolu', 2)
    const [, second] = goalCards(sheet)
    expect(second).toHaveTextContent('At least 2 Riolu in hand')
    expect(second).toHaveTextContent('Waiting')
    expect(running()).toHaveLength(1)

    // Moving to another node doesn't cancel it.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Close' }))
    press('Home')
    press('End')
    sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('Finding odds…')

    fireEvent.click(within(goalCards(sheet)[0]).getByRole('button', { name: 'Cancel' }))
    expect(FakeWorker.all[0].terminated).toBe(true)
    expect(goalCards(sheet)[0]).toHaveTextContent('Cancelled')
    expect(goalCards(sheet)[1]).toHaveTextContent('Finding odds…')
    expect(JSON.parse(running()[0].job.goal)).toMatchObject({ atLeast: 2 })
    answer({ kind: 'odds', odds: 0.25 })
    expect(goalCards(sheet)[1]).toHaveTextContent('25%')
  })

  it("keeps each node's goals there; a setup node has its own, by your turn 1 or 2", async () => {
    await renderReplay()
    let sheet = openAnalysis()
    findOdds(sheet, 'Mega Lucario ex')
    answer({ kind: 'odds', odds: 0.5 })
    fireEvent.click(within(sheet).getByRole('button', { name: 'Close' }))
    press('ArrowLeft')
    sheet = openAnalysis()
    expect(goalCards(sheet)).toEqual([])
    expect(within(sheet).getByRole('combobox', { name: 'By when' })).toHaveValue('yourTurn1')
    fireEvent.click(within(sheet).getByRole('button', { name: 'Close' }))
    press('End')
    sheet = openAnalysis()
    expect(goalCards(sheet)[0]).toHaveTextContent('50%')
  })
})

describe('a result', () => {
  it('lists the unsupported cards and counts the drafts', async () => {
    await renderReplay()
    const sheet = openAnalysis()
    findOdds(sheet, 'Mega Lucario ex')
    answer({ kind: 'odds', odds: 0.5 })
    const [card] = goalCards(sheet)
    // One collapsed line, the cards listed when opened.
    const summary = await within(card).findByText(
      'Card support: 2 unsupported cards · 1 not reviewed yet',
    )
    expect(summary).toBeVisible()
    const details = summary.closest('details')!
    expect(details).toHaveTextContent('Unsupported cards (treated as blank): Hariyama, Poké Pad')
    expect(details).toHaveTextContent("1 card isn't reviewed yet")
    expect(card).not.toHaveTextContent("prizes the log doesn't name")
  })
})

describe('the wide view', () => {
  beforeEach(() => {
    vi.stubGlobal('matchMedia', () => ({
      matches: true,
      addEventListener() {},
      removeEventListener() {},
    }))
  })

  it('puts Log | Analysis tabs in the log column, Log first for a game with no goals', async () => {
    await renderReplay()
    const column = screen.getByRole('region', { name: 'Log and analysis' })
    const tabs = within(column).getAllByRole('tab')
    expect(tabs.map((t) => t.textContent)).toEqual(['Log', 'Analysis'])
    expect(tabs[0]).toHaveAttribute('aria-selected', 'true')
    expect(screen.queryByRole('button', { name: 'Analysis' })).toBeNull()

    fireEvent.click(tabs[1])
    const panel = within(column).getByRole('tabpanel')
    expect(panel).toHaveTextContent('Ask how likely you were to reach a goal from here, and how.')
    // The pick is remembered.
    expect(localStorage.getItem('porytools.replay.tab')).toBe('analysis')
  })
})
