// The Analysis tab end to end through the real WASM solver (no Worker under jsdom, so runs go
// on the main thread), on the solver's tiny-deck test game at your turn 1, after you drew
// Basic Fighting Energy. The fixture is `your_turn_1(TINY_DECK, TINY_HAND, 0, PRIZES_A,
// FIGHTING)` from solver/src/solver/tests.rs, written out as JSON. A file of its own, since
// the card data loads once per file.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import tinyDeck from '../../../solver/tests/fixtures/solver-tiny-deck.json?raw'
import cardsJson from '../../public/data/cards.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  localStorage.clear()
  localStorage.setItem(
    'porytools.replay.session',
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(tinyDeck), notes: [] } }),
  )
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

/** Real searches on a busy machine (the whole suite at once) can take a few seconds. */
const slow = { timeout: 5000 }

function findOdds(sheet: HTMLElement, card: string, n: number) {
  const select = within(sheet).getAllByRole('combobox', { name: 'Card or group' }).at(-1)!
  const option = within(select).getByRole('option', { name: card }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.change(within(sheet).getAllByRole('combobox', { name: 'How many' }).at(-1)!, {
    target: { value: String(n) },
  })
  fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
}

function choose(sheet: HTMLElement, name: string, label: string) {
  const select = within(sheet).getAllByRole('combobox', { name }).at(-1)!
  const option = within(select).getByRole('option', { name: label }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}

describe('the Analysis tab through the WASM solver', () => {
  it('shows the odds the solver finds', async () => {
    render(
      <MemoryRouter initialEntries={['/replay']}>
        <App />
      </MemoryRouter>,
    )
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })

    // In hand: Ultra Ball, Poké Pad, 3 Hariyama, Makuhita, Basic Fighting Energy. Unseen: 2
    // Riolu, Makuhita, 2 Mega Lucario ex, Basic Fighting Energy, Ultra Ball, Poké Pad: 6 of
    // them prizes, 2 in the deck. Only Ultra Ball finds Mega Lucario ex (Poké Pad can't: it
    // has a Rule Box), so it's found when one of the 2 deck cards is one:
    // 1 − C(6,2)/C(8,2) = 13/28 ≈ 46%.
    findOdds(sheet, 'Mega Lucario ex', 1)
    const cards = () => within(sheet).getAllByRole('article')
    expect(await within(cards()[0]).findByText('46%', {}, slow)).toBeVisible()

    // One search: never both copies.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    findOdds(sheet, 'Mega Lucario ex', 2)
    expect(await within(cards()[1]).findByText('0%', {}, slow)).toBeVisible()

    // 3 Hariyama in hand already.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    findOdds(sheet, 'Hariyama', 2)
    expect(await within(cards()[2]).findByText('Already true here', {}, slow)).toBeVisible()

    // Riolu Active, going first on turn 1: attaching the Fighting in hand pays Accelerating
    // Stab {F}, and Can attack ignores the going-first rule.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    choose(sheet, 'Part', 'Can attack')
    choose(sheet, 'Pokémon', 'Riolu')
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    expect(await within(cards()[3]).findByText('100%', {}, slow)).toBeVisible()

    // One Energy a turn: never 2 on Riolu.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    choose(sheet, 'Part', 'Energy attached')
    fireEvent.change(within(sheet).getAllByRole('combobox', { name: 'How many' }).at(-1)!, {
      target: { value: '2' },
    })
    choose(sheet, 'Pokémon', 'Riolu')
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    expect(await within(cards()[4]).findByText('0%', {}, slow)).toBeVisible()

    // Makuhita from your hand onto the Bench.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    choose(sheet, 'Part', 'In play')
    choose(sheet, 'Card or group', 'Makuhita')
    choose(sheet, 'Where', 'On the Bench')
    fireEvent.click(within(sheet).getByRole('button', { name: 'Find odds' }))
    expect(await within(cards()[5]).findByText('100%', {}, slow)).toBeVisible()
  }, 20_000)

  it("lists the goal's outs on a result, an unsupported one marked", async () => {
    render(
      <MemoryRouter initialEntries={['/replay']}>
        <App />
      </MemoryRouter>,
    )
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })

    // Mega Lucario ex (its attacks have no effect yet) and the Ultra Ball still unseen, which
    // finds any Pokémon. Poké Pad can't (a Rule Box), and the Poké Pad left isn't an out.
    findOdds(sheet, 'Mega Lucario ex', 1)
    const card = within(sheet).getAllByRole('article')[0]
    await within(card).findByText('46%', {}, slow)
    expect(within(card).getByText(/^Outs:/).closest('p')).toHaveTextContent(
      'Outs: Mega Lucario ex (unsupported), Ultra Ball',
    )
  }, 20_000)
})
