// The Analysis tab end to end through the real WASM solver (no Worker under jsdom, so runs go
// on the main thread), on a test game going second, after a Poké Pad that found nothing (your
// first deck search: the prizes known). The fixture, `solver-after-first-search.json`, is
// written by the solver's tests (`line_rules.rs`, `no_draw_board`). A file of its own, since
// the card data loads once per file.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import afterFirstSearch from '../../../solver/tests/fixtures/solver-after-first-search.json?raw'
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
    JSON.stringify({ kind: 'study', study: { record: JSON.parse(afterFirstSearch), notes: [] } }),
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

    // In hand: Fighting Gong, Ultra Ball, 4 Psychic Energy; Riolu Active. The prizes are
    // known, so the deck is too: 1 Makuhita (the other is prized), 2 Mega Lucario ex. With no
    // draw a search finds its card for sure: Fighting Gong finds Makuhita.
    findOdds(sheet, 'Makuhita', 1)
    const cards = () => within(sheet).getAllByRole('article')
    expect(await within(cards()[0]).findByText('100%', {}, slow)).toBeVisible()
    expect(cards()[0]).toHaveTextContent('Best line porytools found')

    // One Makuhita left in the deck: never two.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    findOdds(sheet, 'Makuhita', 2)
    expect(await within(cards()[1]).findByText('0%', {}, slow)).toBeVisible()

    // Fighting Gong in hand already.
    fireEvent.click(within(sheet).getByRole('button', { name: 'Add a goal' }))
    findOdds(sheet, 'Fighting Gong', 1)
    expect(await within(cards()[2]).findByText('Already true here', {}, slow)).toBeVisible()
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

    // Mega Lucario ex (its attacks have no effect yet) and the Ultra Ball left in the deck,
    // which finds any Pokémon, and the Ultra Ball in the hand (named once). Poké Pad can't (a
    // Rule Box), nor Fighting Gong (a Stage 1).
    findOdds(sheet, 'Mega Lucario ex', 1)
    const card = within(sheet).getAllByRole('article')[0]
    await within(card).findByText('100%', {}, slow)
    // One collapsed line, the outs listed when opened.
    const outs = within(card)
      .getByText(/^Outs \(/)
      .closest('details')!
    expect(outs).toHaveTextContent(
      'Outs (2, 1 unsupported)Mega Lucario ex (unsupported), Ultra Ball',
    )
  }, 20_000)

  it("copies the answer's line and outs as feedback", async () => {
    const written: string[] = []
    vi.stubGlobal('navigator', {
      ...navigator,
      clipboard: { writeText: (t: string) => (written.push(t), Promise.resolve()) },
    })
    render(
      <MemoryRouter initialEntries={['/replay']}>
        <App />
      </MemoryRouter>,
    )
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
    const sheet = screen.getByRole('dialog', { name: 'Analysis' })

    // Only Ultra Ball (in hand) finds Mega Lucario ex: its line.
    findOdds(sheet, 'Mega Lucario ex', 1)
    const card = within(sheet).getAllByRole('article')[0]
    await within(card).findByText('100%', {}, slow)
    fireEvent.click(within(card).getByRole('button', { name: 'Report issue' }))
    fireEvent.click(within(card).getByRole('button', { name: 'Copy' }))
    await waitFor(() => expect(written).toHaveLength(1))
    const json = JSON.parse(written[0])
    expect(json.answer.odds).toBe(1)
    expect(json.answer.line.join(' ')).toMatch(/Ultra Ball/)
    expect(json.outs).toEqual(['Mega Lucario ex', 'Ultra Ball', 'Ultra Ball (in your hand)'])
    expect(json.notConsidered).toEqual([])
  }, 20_000)
})
