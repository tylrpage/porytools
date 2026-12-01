// New from a decklist on /replay (node 0 of a new game) and the odds page's Odds from here,
// with the real card data and a real tournament decklist (internal test set; nothing from
// it is published). A file of its own, since the card data loads once per file.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import testDecklists from '../../../data/test-decklists.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const LIST = Object.values(
  (JSON.parse(testDecklists) as { lists: Record<string, string[]> }).lists,
)[0].join('\n')

let copied = ''
beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
  copied = ''
  vi.stubGlobal('navigator', {
    clipboard: {
      writeText: (t: string) => {
        copied = t
        return Promise.resolve()
      },
    },
  })
})

const renderAt = (path: string) =>
  render(
    <MemoryRouter initialEntries={[path]}>
      <App />
    </MemoryRouter>,
  )

const caption = () => document.querySelector('.caption')!.textContent

/** The log is a sheet over the board in the narrow test window. */
const openLog = () => {
  fireEvent.click(screen.getByRole('button', { name: 'Log' }))
  return screen.getByRole('dialog', { name: 'Log' })
}

async function openNewGame() {
  const zone = await screen.findByRole('region', { name: 'New from a decklist' })
  fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
  return screen.findByRole('slider', { name: 'Action' })
}

describe('New from a decklist', () => {
  it('fills the box with the deck last typed on the deck or odds page', async () => {
    localStorage.setItem('porytools.decklist', LIST)
    renderAt('/replay')
    const zone = await screen.findByRole('region', { name: 'New from a decklist' })
    expect(within(zone).getByLabelText('Decklist')).toHaveValue(LIST)
  })

  it('opens a real decklist at node 0: your deck, empty mats, the opponent only named', async () => {
    localStorage.setItem('porytools.decklist', LIST)
    renderAt('/replay')
    const slider = await openNewGame()

    // The timeline is a single point, and the scrub buttons are disabled.
    expect(slider).toHaveAttribute('max', '0')
    for (const name of ['Previous turn', 'Previous action', 'Next action', 'Next turn'])
      expect(screen.getByRole('button', { name })).toBeDisabled()
    expect(caption()).toMatch(/New game from your decklist/)

    const you = screen.getByRole('region', { name: 'You' })
    expect(within(you).getByRole('button', { name: 'Deck: 60 cards' })).toBeInTheDocument()
    expect(within(you).getByRole('button', { name: 'Prizes: 0 cards' })).toBeInTheDocument()
    expect(within(you).getByRole('button', { name: 'Discard pile: 0 cards' })).toBeInTheDocument()
    // Your deck's list is your decklist, every card not seen yet.
    fireEvent.click(within(you).getByRole('button', { name: 'Deck: 60 cards' }))
    expect(screen.getByRole('dialog', { name: /60/ })).toBeInTheDocument()
    fireEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Close' }))

    // The passive opponent's cards are unknown: their area is only their name.
    const opponent = screen.getByRole('region', { name: 'Opponent' })
    expect(within(opponent).queryAllByRole('button')).toEqual([])
    expect(within(opponent).getByText('Opponent')).toBeVisible()
    // One log entry, under Setup.
    const log = openLog()
    expect(within(log).getByRole('heading', { name: 'Setup' })).toBeInTheDocument()
    expect(log.querySelectorAll('.log-entry')).toHaveLength(1)
    expect(
      within(log).getByRole('button', { name: 'New game from your decklist' }),
    ).toBeInTheDocument()
  })

  it('takes a note at node 0, and Copy Study then paste gives the node 0 Study back', async () => {
    localStorage.setItem('porytools.decklist', LIST)
    renderAt('/replay')
    await openNewGame()
    let log = openLog()
    fireEvent.click(within(log).getByRole('button', { name: 'Add note' }))
    fireEvent.change(screen.getByLabelText('Note'), { target: { value: 'Mulligans hurt' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save note' }))
    expect(within(log).getByText('Mulligans hurt')).toBeInTheDocument()
    expect(within(log).getByRole('img', { name: 'Has a note' })).toBeInTheDocument()
    expect(document.querySelectorAll('.tl-mark.note')).toHaveLength(1)
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))

    fireEvent.click(screen.getByRole('button', { name: 'Copy Study' }))
    await screen.findByRole('button', { name: 'Copied' })
    const code = copied

    // A note is work: Start over asks first.
    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Start over' })).getByRole('button', {
        name: 'Start over',
      }),
    )
    const zone = await screen.findByRole('region', { name: 'Paste a Study' })
    fireEvent.change(within(zone).getByLabelText('Study'), { target: { value: code } })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    const slider = await screen.findByRole('slider', { name: 'Action' })
    expect(slider).toHaveAttribute('max', '0')
    expect(caption()).toMatch(/New game from your decklist/)
    log = openLog()
    expect(within(log).getByText('Mulligans hurt')).toBeInTheDocument()
  })

  it("says why when the parser can't read the list, and opens nothing", async () => {
    renderAt('/replay')
    const zone = await screen.findByRole('region', { name: 'New from a decklist' })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    expect(within(zone).getByText('Paste a decklist first.')).toBeInTheDocument()

    fireEvent.change(within(zone).getByLabelText('Decklist'), {
      target: { value: 'Pokémon: 1\nfour Dreepy please' },
    })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    expect(within(zone).getByText(/Couldn't read "four Dreepy please"/)).toBeInTheDocument()
    expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
  })
})

describe('Odds from here', () => {
  it('opens New from a decklist with the odds page deck filled in', async () => {
    localStorage.setItem('porytools.decklist', LIST)
    renderAt('/odds')
    fireEvent.click(await screen.findByRole('link', { name: /Odds from here/ }))
    const zone = await screen.findByRole('region', { name: 'New from a decklist' })
    expect(within(zone).getByLabelText('Decklist')).toHaveValue(LIST)
  })

  it("goes through Start over's confirm when the open Study has a note", async () => {
    localStorage.setItem('porytools.decklist', LIST)
    renderAt('/replay')
    await openNewGame()
    const log = openLog()
    fireEvent.click(within(log).getByRole('button', { name: 'Add note' }))
    fireEvent.change(screen.getByLabelText('Note'), { target: { value: 'Keep me' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save note' }))
    cleanup()

    renderAt('/odds')
    fireEvent.click(await screen.findByRole('link', { name: /Odds from here/ }))
    // Cancel keeps the Study.
    const dialog = await screen.findByRole('dialog', { name: 'Start over' })
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(screen.getByRole('slider', { name: 'Action' })).toBeInTheDocument()
    cleanup()

    renderAt('/odds')
    fireEvent.click(await screen.findByRole('link', { name: /Odds from here/ }))
    fireEvent.click(
      within(await screen.findByRole('dialog', { name: 'Start over' })).getByRole('button', {
        name: 'Start over',
      }),
    )
    const zone = await screen.findByRole('region', { name: 'New from a decklist' })
    expect(within(zone).getByLabelText('Decklist')).toHaveValue(LIST)
  })

  it('closes a Study with nothing to lose at once', async () => {
    localStorage.setItem('porytools.decklist', LIST)
    renderAt('/replay')
    await openNewGame()
    cleanup()

    renderAt('/odds')
    fireEvent.click(await screen.findByRole('link', { name: /Odds from here/ }))
    const zone = await screen.findByRole('region', { name: 'New from a decklist' })
    expect(within(zone).getByLabelText('Decklist')).toHaveValue(LIST)
    expect(screen.queryByRole('dialog')).toBeNull()
  })
})
