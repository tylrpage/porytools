// The line tree on the Analysis tab (docs/replay-viewer.md, "The line tree"), with the runs
// stubbed: a fake Worker takes each run and the test answers it with a fixed tree. The tree
// is the reference search's for the tiny-deck test game at your turn 1
// (`solver-tiny-deck.json`), "Mega Lucario ex in hand", kept by the solver's tests
// (`solver-tiny-deck-reference-answer.json`): today's tree shape with chance steps.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import referenceAnswer from '../../../solver/tests/fixtures/solver-tiny-deck-reference-answer.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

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
        new Response(url.endsWith('card-support.json') ? '{"version":1,"cards":{}}' : cardsJson),
    ),
  )
})

afterEach(() => {
  vi.unstubAllGlobals()
})

const press = (key: string) =>
  fireEvent.keyDown(screen.getByRole('slider', { name: 'Action' }), { key })

const renderReplay = async () => {
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )
  await screen.findByRole('slider', { name: 'Action' })
  press('End')
}

const openAnalysis = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  return screen.getByRole('dialog', { name: 'Analysis' })
}

function findOdds(sheet: HTMLElement, card: string, n = 1) {
  const select = within(sheet).getAllByRole('combobox', { name: 'Card or group' }).at(-1)!
  const option = within(select).getByRole('option', { name: card }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.change(within(sheet).getAllByRole('combobox', { name: 'How many' }).at(-1)!, {
    target: { value: String(n) },
  })
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
}

/** The reference search's tree for the run going ("Mega Lucario ex in hand" at the end of the
 *  tiny deck: a tree with chance steps, before the first deck search where the line rules
 *  don't answer yet), kept by the solver's tests. */
function solved(): GoalAnswer {
  expect(running()).toHaveLength(1)
  return JSON.parse(referenceAnswer) as GoalAnswer
}

/** Your turn 1 with a goal's tree shown: the sheet. */
async function withTree() {
  await renderReplay()
  const sheet = openAnalysis()
  findOdds(sheet, 'Mega Lucario ex')
  answer(solved())
  return sheet
}

const tree = (sheet: HTMLElement) => within(sheet).getByRole('list', { name: 'Line tree' })
const slider = () => screen.getByRole('slider', { name: 'Action' })
const folds = (sheet: HTMLElement) =>
  within(tree(sheet)).getAllByRole('button', { name: /^(Fold|Unfold) / })
const outcomeRows = (sheet: HTMLElement) =>
  within(tree(sheet)).getAllByRole('button', { name: / · \d+% · then / })
const ultraBall = (sheet: HTMLElement) =>
  within(tree(sheet)).getAllByRole('button', { name: /Ultra Ball.*Show it$/ })

describe('the line tree', () => {
  it('opens along the likeliest line: a chance step, its outcome, the play and the goal', async () => {
    const sheet = await withTree()
    const t = tree(sheet)
    expect(within(t).getByText('Your prizes')).toBeVisible()
    // Outcomes likeliest first, the likeliest unfolded, the others folded. The likeliest
    // leaves Mega Lucario ex in the deck: 6 of the 8 unseen cards are prizes.
    expect(folds(sheet).map((b) => b.getAttribute('aria-expanded'))).toEqual([
      'true',
      'false',
      'false',
      'false',
    ])
    const outcomes = outcomeRows(sheet).map((b) => b.textContent!)
    expect(outcomes[0]).toMatch(/ · 14% · then 100%$/)
    const chances = outcomes.map((o) => Number(/ · (\d+)% · then/.exec(o)![1]))
    expect([...chances].sort((a, b) => b - a)).toEqual(chances)
    // Ultra Ball's play, with its discards and its search, is one row in its log sentence.
    expect(within(t).getAllByRole('button', { name: /Show it$/ })).toEqual(ultraBall(sheet))
    expect(ultraBall(sheet)).toHaveLength(1)
    expect(t).toHaveTextContent('Goal reached')
  })

  it('shows the top 4 outcomes, the rest behind "n more", and merges the ones with no way', async () => {
    const sheet = await withTree()
    expect(folds(sheet)).toHaveLength(4)
    // 6 unseen cards, 2 of them Mega Lucario ex: both prized C(6,4)/C(8,6) = 15/28.
    expect(tree(sheet)).toHaveTextContent('Anything else · 54% · 0%')
    fireEvent.click(within(tree(sheet)).getByRole('button', { name: '2 more prize sets' }))
    // The 2 more, listed with their chance and odds.
    expect(tree(sheet).textContent!.match(/ · then /g)).toHaveLength(6)
    expect(within(tree(sheet)).queryByRole('button', { name: /more prize sets/ })).toBeNull()
  })

  it('shows a row on the board as a line; Back to the main line and Esc return', async () => {
    const sheet = await withTree()
    const study = localStorage.getItem('porytools.replay.session')
    const before = slider().getAttribute('aria-valuetext')
    fireEvent.click(ultraBall(sheet)[0])
    // On a phone the sheet closes to show the board there.
    expect(screen.queryByRole('dialog', { name: 'Analysis' })).toBeNull()
    expect(screen.getByText(/^Line:/)).toHaveTextContent(/If your prizes are .* \(14%\)/)
    expect(slider().getAttribute('aria-valuetext')).not.toBe(before)
    expect(document.querySelector('.tl-mark.branch')).not.toBeNull()
    // The log shows the line as a branch.
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log).toHaveTextContent(/↳ If your prizes are .* \(14%\)/)
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))
    // The row shown is highlighted.
    let again = openAnalysis()
    expect(ultraBall(again)[0]).toHaveAttribute('aria-current', 'true')
    fireEvent.click(within(again).getByRole('button', { name: 'Close' }))

    fireEvent.click(screen.getByRole('button', { name: 'Back to the main line' }))
    expect(screen.queryByText(/^Line:/)).toBeNull()
    expect(slider().getAttribute('aria-valuetext')).toBe(before)

    // A chance outcome's row shows its line too; Esc returns.
    again = openAnalysis()
    fireEvent.click(outcomeRows(again)[1])
    expect(screen.getByText(/^Line:/)).toHaveTextContent(/\(7%\)/)
    fireEvent.keyDown(window, { key: 'Escape' })
    expect(screen.queryByText(/^Line:/)).toBeNull()
    expect(slider().getAttribute('aria-valuetext')).toBe(before)
    // Lines are never in the Study.
    expect(localStorage.getItem('porytools.replay.session')).toBe(study)
  })

  it('reopens the sheet at the same place in the tree, scroll included', async () => {
    const sheet = await withTree()
    fireEvent.click(within(tree(sheet)).getAllByRole('button', { name: /^Unfold / })[0])
    const box = sheet.querySelector<HTMLElement>('.analysis')!
    box.scrollTop = 120
    fireEvent.scroll(box)
    fireEvent.click(ultraBall(sheet)[0])
    expect(screen.queryByRole('dialog', { name: 'Analysis' })).toBeNull()
    const again = openAnalysis()
    expect(folds(again).map((b) => b.getAttribute('aria-expanded'))).toEqual([
      'true',
      'true',
      'false',
      'false',
    ])
    expect(again.querySelector<HTMLElement>('.analysis')!.scrollTop).toBe(120)
  })
})
