// The replay viewer with support info off, as it is until analysis (M6) turns it on
// (docs/engine.md, "Status: support and review"): it doesn't load card-support.json, so it
// says nothing about support or review, and works when that file can't load (owner,
// 2026-11-29). The marks themselves are tested in Replay.support.test.tsx. A file of its own,
// since the card data loads once per file.
import { fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'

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
    vi.fn(async (url: string) =>
      url.endsWith('card-support.json')
        ? new Response('', { status: 404 })
        : new Response(cardsJson),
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

/** Opens a card's close-up from its button and returns the dialog's text, then closes it. */
function closeUpText(button: HTMLElement, name: string): string {
  fireEvent.click(button)
  const dialog = screen.getByRole('dialog', { name })
  const text = dialog.textContent ?? ''
  fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
  return text
}

describe('support info on the replay viewer without analysis', () => {
  it('marks no card as unsupported on the board or in the log', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    fireEvent.keyDown(window, { key: 'End' })
    const you = screen.getByRole('region', { name: 'Player 1' })
    // Mega Lucario ex and Air Balloon are unsupported, but nothing says so here.
    expect(
      within(you).getByRole('button', { name: /^Bench: Mega Lucario ex, / }),
    ).not.toHaveAccessibleName(/unsupported/)
    const hand = within(you).getByRole('list', { name: 'Hand' })
    expect(within(hand).getByRole('button', { name: 'Air Balloon' })).toBeInTheDocument()
    expect(document.querySelector('.unsupported-mark')).toBeNull()

    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(within(log).getAllByRole('button', { name: 'Close-up: Riolu' }).length).toBeGreaterThan(
      0,
    )
    expect(within(log).queryAllByRole('button', { name: /unsupported/ })).toEqual([])
  })

  it('says nothing about support or review in the close-up', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    fireEvent.keyDown(window, { key: 'End' })
    const you = screen.getByRole('region', { name: 'Player 1' })
    const hand = within(you).getByRole('list', { name: 'Hand' })

    const lucario = closeUpText(
      within(you).getByRole('button', { name: /^Bench: Mega Lucario ex/ }),
      'Mega Lucario ex',
    )
    expect(lucario).not.toMatch(/Unsupported|Not yet reviewed/)
    const balloon = closeUpText(
      within(hand).getByRole('button', { name: /^Air Balloon/ }),
      'Air Balloon',
    )
    expect(balloon).not.toMatch('Unsupported')

    // Switch is a draft.
    const switchText = closeUpText(within(hand).getByRole('button', { name: 'Switch' }), 'Switch')
    expect(switchText).not.toMatch('Not yet reviewed')
  })

  it('never fetches card-support.json', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    const urls = vi.mocked(fetch).mock.calls.map(([url]) => String(url))
    expect(urls.filter((u) => u.endsWith('card-support.json'))).toEqual([])
  })
})
