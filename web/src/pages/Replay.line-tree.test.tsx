// The line tree on the Analysis tab (docs/replay-viewer.md, "The line tree"), with the runs
// stubbed: a fake Worker takes each run and the test answers it with a fixed tree. The tree
// is the line rules' for "Makuhita in hand" with Lillie's Determination and Judge in the hand
// (`solver-options-board.json`, `solver-options-answer.json`, kept by the solver's tests): a
// decision with two options, each with its own draw's groups.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { answer, FakeWorker, running } from '../game/fakeAnalysisWorker.ts'
import { loadSolver } from '../game/solver.ts'
import type { GoalAnswer } from '../game/types/GoalAnswer.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import board from '../../../solver/tests/fixtures/solver-options-board.json?raw'
import optionsAnswer from '../../../solver/tests/fixtures/solver-options-answer.json?raw'
import meowthBoard from '../../../solver/tests/fixtures/solver-meowth-board.json?raw'
import meowthAnswer from '../../../solver/tests/fixtures/solver-meowth-answer.json?raw'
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
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(board), notes: [] } }),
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

/** The line rules' tree for the run going, kept by the solver's tests. */
function solved(): GoalAnswer {
  expect(running()).toHaveLength(1)
  return JSON.parse(optionsAnswer) as GoalAnswer
}

/** The board with "Makuhita in hand"'s tree shown: the sheet. */
async function withTree() {
  await renderReplay()
  const sheet = openAnalysis()
  findOdds(sheet, 'Makuhita')
  answer(solved())
  return sheet
}

const tree = (sheet: HTMLElement) => within(sheet).getByRole('list', { name: 'Line tree' })
const slider = () => screen.getByRole('slider', { name: 'Action' })
const picker = (sheet: HTMLElement, name: string) =>
  within(tree(sheet)).getByRole('combobox', { name }) as HTMLSelectElement
const picked = (select: HTMLSelectElement) => select.selectedOptions[0].textContent
const choices = (select: HTMLSelectElement) =>
  within(select)
    .getAllByRole('option')
    .map((o) => o.textContent)
const pick = (select: HTMLSelectElement, text: string) => {
  const option = within(select).getByRole('option', { name: text }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}
/** The line's rows that show the board, in order, by their sentence. */
const rows = (sheet: HTMLElement) =>
  within(tree(sheet))
    .queryAllByRole('button', { name: /Show it$/ })
    .map((b) => b.textContent)

describe('the line tree', () => {
  it('shows the default line: the best option, then the likeliest group that can reach', async () => {
    const sheet = await withTree()
    const options = picker(sheet, 'Your play')
    expect(choices(options)).toEqual(["Play Lillie's Determination · 98%", 'Play Judge · 75%'])
    expect(picked(options)).toBe("Play Lillie's Determination · 98%")
    const draw = picker(sheet, 'If you draw')
    // Every group, likeliest first, with its chance and its odds after; the rest has no way.
    expect(choices(draw)).toEqual([
      'Makuhita · 91% → 100%',
      'A search for Makuhita · 7% → 100%',
      'No way to the goal · 2%',
    ])
    expect(picked(draw)).toBe('Makuhita · 91% → 100%')
    expect(tree(sheet)).toHaveTextContent(/For example: .*Makuhita/)
    // The cards the group is named for are marked in the example hand; the rest are not.
    const marked = [...tree(sheet).querySelectorAll('.line-example-out')].map((e) => e.textContent)
    expect(marked).toEqual(['Makuhita'])
    // One row per action in its log sentence: the Energy, then Lillie's with its draw, before
    // the picker over what it drew.
    const actions = rows(sheet)
    expect(actions).toHaveLength(2)
    expect(actions[0]).toMatch(/Energy/)
    expect(actions[1]).toMatch(/Lillie's Determination/)
    const lillies = within(tree(sheet)).getByRole('button', { name: /Lillie's.*Show it$/ })
    expect(lillies.compareDocumentPosition(draw) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(tree(sheet)).toHaveTextContent('Goal reached')
    // No nesting: the tree is one flat list.
    expect(tree(sheet).querySelector('ul')).toBeNull()
  })

  it('rewrites the rows below a picker at once, with no rerun', async () => {
    const sheet = await withTree()
    const runs = FakeWorker.all.reduce((n, w) => n + w.posted.length, 0)
    pick(picker(sheet, 'Your play'), 'Play Judge · 75%')
    // Judge's draw, its own groups: Lillie's row and draw are gone.
    expect(rows(sheet).at(-1)).toMatch(/Judge/)
    expect(rows(sheet).some((r) => /Lillie's/.test(r!))).toBe(false)
    expect(choices(picker(sheet, 'If you draw'))[0]).toBe('Makuhita · 58% → 100%')
    // A group whose line plays a search: its row appears only under that group.
    pick(picker(sheet, 'If you draw'), 'A search for Makuhita · 17% → 100%')
    expect(rows(sheet).at(-1)).toMatch(/Poké Pad/)
    pick(picker(sheet, 'If you draw'), 'No way to the goal · 25%')
    expect(rows(sheet).some((r) => /Poké Pad/.test(r!))).toBe(false)
    // With no node for Judge in that line, its play still comes before the picker.
    expect(tree(sheet)).toHaveTextContent(/Play Judge\s*If you draw/)
    expect(tree(sheet)).toHaveTextContent("Can't reach the goal")
    expect(FakeWorker.all.reduce((n, w) => n + w.posted.length, 0)).toBe(runs)
  })

  it('opens the line shown on the board as a branch, dealing the group picked', async () => {
    const sheet = await withTree()
    const study = localStorage.getItem('porytools.replay.session')
    const before = slider().getAttribute('aria-valuetext')
    pick(picker(sheet, 'If you draw'), 'A search for Makuhita · 7% → 100%')
    const pad = within(tree(sheet)).getByRole('button', { name: /Poké Pad.*Show it$/ })
    fireEvent.click(pad)
    // On a phone the sheet closes to show the board there.
    expect(screen.queryByRole('dialog', { name: 'Analysis' })).toBeNull()
    expect(screen.getByText(/^Line:/)).toHaveTextContent(
      "Play Lillie's Determination, then if you draw a search for Makuhita (7%)",
    )
    expect(slider().getAttribute('aria-valuetext')).not.toBe(before)
    expect(document.querySelector('.tl-mark.branch')).not.toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log).toHaveTextContent(/↳ .*if you draw a search for Makuhita \(7%\)/)
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))
    // The row shown is highlighted, the picks kept.
    const again = openAnalysis()
    expect(picked(picker(again, 'If you draw'))).toBe('A search for Makuhita · 7% → 100%')
    expect(within(tree(again)).getByRole('button', { name: /Poké Pad.*Show it$/ })).toHaveAttribute(
      'aria-current',
      'true',
    )
    fireEvent.click(within(again).getByRole('button', { name: 'Close' }))
    fireEvent.click(screen.getByRole('button', { name: 'Back to the main line' }))
    expect(screen.queryByText(/^Line:/)).toBeNull()
    expect(slider().getAttribute('aria-valuetext')).toBe(before)
    // Lines are never in the Study.
    expect(localStorage.getItem('porytools.replay.session')).toBe(study)
  })

  it('reopens the sheet at the same picks and scroll', async () => {
    const sheet = await withTree()
    pick(picker(sheet, 'Your play'), 'Play Judge · 75%')
    const box = sheet.querySelector<HTMLElement>('.analysis')!
    box.scrollTop = 120
    fireEvent.scroll(box)
    fireEvent.click(within(tree(sheet)).getAllByRole('button', { name: /Show it$/ })[0])
    expect(screen.queryByRole('dialog', { name: 'Analysis' })).toBeNull()
    const again = openAnalysis()
    expect(picked(picker(again, 'Your play'))).toBe('Play Judge · 75%')
    expect(again.querySelector<HTMLElement>('.analysis')!.scrollTop).toBe(120)
  })

  it('shows the best line odds, and the odds with the options picked', async () => {
    const sheet = await withTree()
    const card = within(sheet).getByRole('article', { name: /Makuhita/ })
    expect(card).toHaveTextContent(/Best line porytools found\s*98%/)
    expect(card).toHaveTextContent('With your choices: 98%')
    pick(picker(sheet, 'Your play'), 'Play Judge · 75%')
    expect(card).toHaveTextContent(/Best line porytools found\s*98%/)
    expect(card).toHaveTextContent('With your choices: 75%')
    // Looking at another group changes nothing about how you play.
    pick(picker(sheet, 'If you draw'), 'No way to the goal · 25%')
    expect(card).toHaveTextContent('With your choices: 75%')
  })

  it("groups a play choice with the plays made only because it's picked", async () => {
    const sheet = await withTree()
    const li = (el: HTMLElement) => el.closest('li')!
    const energy = within(tree(sheet)).getByRole('button', { name: /Energy.*Show it$/ })
    const lillies = within(tree(sheet)).getByRole('button', { name: /Lillie's.*Show it$/ })
    // Lillie's Determination is played only if picked: in the group, which ends with it.
    expect(li(picker(sheet, 'Your play'))).toHaveClass('in-option')
    expect(li(lillies)).toHaveClass('in-option', 'option-end')
    // The Energy before the choice and the draw's picker after it are not.
    expect(li(energy)).not.toHaveClass('in-option')
    expect(li(picker(sheet, 'If you draw'))).not.toHaveClass('in-option')
  })

  it('tells your plays apart from what a draw gave', async () => {
    const sheet = await withTree()
    expect(picker(sheet, 'Your play').closest('.line-picker')).toHaveClass('choice')
    expect(picker(sheet, 'If you draw').closest('.line-picker')).toHaveClass('outcome')
  })
})

describe('a search picking between options', () => {
  beforeEach(() => {
    localStorage.setItem(
      'porytools.replay.session',
      JSON.stringify({ kind: 'study', study: { record: JSON.parse(meowthBoard), notes: [] } }),
    )
  })

  it("comes after the row of the play whose search it answers (Meowth ex's Ability)", async () => {
    await renderReplay()
    const sheet = openAnalysis()
    findOdds(sheet, 'Makuhita')
    answer(JSON.parse(meowthAnswer) as GoalAnswer)
    const options = picker(sheet, 'Your play')
    expect(choices(options)).toEqual([
      "Take Lillie's Determination · 95%",
      // The test-only Draw 4 Supporter has no entry in cards.json: its print's label.
      'Take TEST 5 · 62%',
    ])
    const meowth = within(tree(sheet))
      .getAllByRole('button', { name: /Meowth ex.*Show it$/ })
      .at(-1)!
    expect(meowth.compareDocumentPosition(options) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    // Both picks go on to the same plays: the group is the picker alone.
    expect(options.closest('li')).toHaveClass('in-option', 'option-end')
    const after = within(tree(sheet))
      .getAllByRole('button', { name: /Show it$/ })
      .at(-1)!
    expect(after.closest('li')).not.toHaveClass('in-option')
  })
})
