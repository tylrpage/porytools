// The replay viewer's support and review marks with support info on, as analysis (M6) will
// show them (docs/engine.md, "Status: support and review"), with the real card data and card
// status data. Off, as the replay viewer is today: Replay.support-off.test.tsx. A file of
// its own, since the card data loads once per file.
import { fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import type { CardSupportData } from '../game/types/CardSupportData.ts'

/** The cards these tests look at, by display print. */
const support: CardSupportData = {
  version: 1,
  cards: {
    'ASC-113': { unsupported: ['Aura Jab', 'Mega Brave'] }, // Mega Lucario ex
    'ASC-112': { unsupported: ['Accelerating Stab'] }, // Riolu
    'ASC-181': { unsupported: [] }, // Air Balloon
    '30C-127': { review: 'draft' }, // Switch
    'MEG-72': { review: 'verified' }, // Makuhita
  },
}

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal(
    'fetch',
    vi.fn(
      async (url: string) =>
        new Response(url.endsWith('card-support.json') ? JSON.stringify(support) : cardsJson),
    ),
  )
})

const renderReplay = () =>
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )

async function openSample(name: RegExp) {
  const zone = await screen.findByRole('region', { name: 'Paste a Study' })
  const select = within(zone).getByRole('combobox', { name: 'Sample' }) as HTMLSelectElement
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
  await screen.findByRole('slider', { name: 'Action' })
}

/** Opens the Analysis sheet and waits for the support data to reach the board. */
async function openAnalysis() {
  fireEvent.click(screen.getByRole('button', { name: 'Analysis' }))
  await waitFor(() => expect(document.querySelector('.unsupported-mark')).not.toBeNull())
  return screen.getByRole('dialog', { name: 'Analysis' })
}

/** Opens a card's close-up from its button and returns the dialog's text, then closes it. */
function closeUpText(button: HTMLElement, name: string): string {
  fireEvent.click(button)
  const dialog = screen.getByRole('dialog', { name })
  const text = dialog.textContent ?? ''
  fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
  return text
}

describe('support and review on the replay viewer while Analysis is open', () => {
  it('loads the support data the first time Analysis opens, and marks cards only while it is open', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    fireEvent.keyDown(window, { key: 'End' })
    const supportFetches = () =>
      vi.mocked(fetch).mock.calls.filter(([url]) => String(url).endsWith('card-support.json'))
    const hand = () =>
      within(screen.getByRole('region', { name: 'Player 1' })).getByRole('list', { name: 'Hand' })
    expect(within(hand()).getByRole('button', { name: 'Air Balloon' })).toBeInTheDocument()
    expect(supportFetches()).toEqual([])

    const sheet = await openAnalysis()
    expect(supportFetches()).toHaveLength(1)
    expect(
      within(hand()).getByRole('button', { name: 'Air Balloon, unsupported' }),
    ).toBeInTheDocument()

    fireEvent.click(within(sheet).getByRole('button', { name: 'Close' }))
    expect(within(hand()).getByRole('button', { name: 'Air Balloon' })).toBeInTheDocument()
    expect(document.querySelector('.unsupported-mark')).toBeNull()
  })

  it('marks unsupported cards on the board and in the log', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    fireEvent.keyDown(window, { key: 'End' })
    await openAnalysis()
    const you = screen.getByRole('region', { name: 'Player 1' })
    // Makuhita (vanilla) is supported; Mega Lucario ex (Aura Jab, Mega Brave) isn't.
    expect(
      within(you).getByRole('button', { name: /^Active: Makuhita, / }),
    ).not.toHaveAccessibleName(/unsupported/)
    expect(
      within(you).getByRole('button', { name: /^Bench: Mega Lucario ex, unsupported, / }),
    ).toBeInTheDocument()
    // Air Balloon (a Tool with no effect yet) in the hand; Switch (a draft) gets no mark.
    const hand = within(you).getByRole('list', { name: 'Hand' })
    expect(
      within(hand).getByRole('button', { name: 'Air Balloon, unsupported' }),
    ).toBeInTheDocument()
    expect(within(hand).getByRole('button', { name: 'Switch' })).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(
      within(log).getAllByRole('button', { name: 'Close-up: Riolu, unsupported' }).length,
    ).toBeGreaterThan(0)
    expect(
      within(log).getAllByRole('button', { name: 'Close-up: Makuhita' }).length,
    ).toBeGreaterThan(0)
  })

  it("marks unsupported cards in the close-up's card lists", async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    fireEvent.keyDown(window, { key: 'End' })
    await openAnalysis()
    const you = screen.getByRole('region', { name: 'Player 1' })
    // Mega Lucario ex evolved from Riolu (unsupported).
    fireEvent.click(within(you).getByRole('button', { name: /^Bench: Mega Lucario ex/ }))
    const dialog = screen.getByRole('dialog', { name: 'Mega Lucario ex' })
    expect(within(dialog).getByRole('button', { name: 'Riolu, unsupported' })).toBeInTheDocument()
    expect(dialog.querySelector('.list-cards .unsupported-mark')).not.toBeNull()
  })

  it("says what isn't supported, or that a draft isn't reviewed, in the close-up", async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    fireEvent.keyDown(window, { key: 'End' })
    await openAnalysis()
    const you = screen.getByRole('region', { name: 'Player 1' })
    const hand = within(you).getByRole('list', { name: 'Hand' })

    const lucario = closeUpText(
      within(you).getByRole('button', { name: /^Bench: Mega Lucario ex/ }),
      'Mega Lucario ex',
    )
    expect(lucario).toMatch('Unsupported: Aura Jab and Mega Brave have no effect yet.')
    expect(lucario).not.toMatch('Not yet reviewed')

    const balloon = closeUpText(
      within(hand).getByRole('button', { name: /^Air Balloon/ }),
      'Air Balloon',
    )
    expect(balloon).toMatch('Unsupported: it has no effect yet.')

    const switchText = closeUpText(within(hand).getByRole('button', { name: 'Switch' }), 'Switch')
    expect(switchText).toMatch('Not yet reviewed')
    expect(switchText).not.toMatch('Unsupported')

    const makuhita = closeUpText(
      within(you).getByRole('button', { name: /^Active: Makuhita/ }),
      'Makuhita',
    )
    expect(makuhita).not.toMatch(/Unsupported|Not yet reviewed/)
  })
})
