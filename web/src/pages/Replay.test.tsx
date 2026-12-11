import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import LZString from 'lz-string'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'

// The page loads the solver without bytes; loading it here first makes that a cache hit.
beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch()))
})

const renderReplay = () =>
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )

const caption = () => document.querySelector('.caption')!.textContent

/** From the empty state: fills the Game record box with a sample and opens it. */
async function openSample(name: RegExp) {
  const zone = await screen.findByRole('region', { name: 'Paste a Study' })
  const select = within(zone).getByRole('combobox', { name: 'Sample' }) as HTMLSelectElement
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
  fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
}

describe('replay page', () => {
  it('plays an engine record with a Knock Out', async () => {
    renderReplay()
    await openSample(/A Knock Out/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.keyDown(window, { key: 'End' })
    const last: string[] = []
    for (let i = 0; i < 4; i++) {
      last.unshift(caption() ?? '')
      fireEvent.keyDown(window, { key: 'ArrowLeft' })
    }
    expect(last[0]).toMatch(/is Knocked Out/)
    expect(last[1]).toMatch(/Take 2 Prize cards/)
    expect(last[2]).toMatch(/Promote .* to the Active Spot/)
    expect(last[3]).toMatch(/End turn/)
  })

  it('steps through the sample game', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    const slider = await screen.findByRole('slider', { name: 'Action' })
    expect(caption()).toMatch(/Start of the game/)
    const last = Number(slider.getAttribute('max'))
    expect(last).toBeGreaterThan(40)

    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    expect(caption()).toMatch(/coin flip/)
    expect(slider).toHaveAttribute('aria-valuetext', expect.stringMatching(/^Action 1 of/))

    // Keys step and jump turns.
    fireEvent.keyDown(window, { key: 'End' })
    expect(caption()).toMatch(/Game over: Opponent wins/)
    const you = screen.getByRole('region', { name: 'You' })
    expect(within(you).getByRole('button', { name: 'Prizes: 6 cards' })).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'Home' })
    fireEvent.keyDown(window, { key: 'ArrowRight', shiftKey: true })
    expect(slider).toHaveAttribute('aria-valuetext', expect.stringMatching(/Your turn 1$/))
  })

  it('draws the board: Pokémon with damage and Energy, piles, a revealed card', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    const slider = await screen.findByRole('slider', { name: 'Action' })
    // Just after the opponent's first attack (action 20 of the Live sample).
    fireEvent.change(slider, { target: { value: '20' } })
    expect(caption()).toMatch(/attacks/)
    const you = screen.getByRole('region', { name: 'You' })
    expect(
      within(you).getByRole('button', { name: /^Active: .*10 damage.*changed by this action/ }),
    ).toBeInTheDocument()
    const opponent = screen.getByRole('region', { name: 'Opponent' })
    expect(
      within(opponent).getByRole('button', { name: 'Bench: ASC 158, MEE 2' }),
    ).toBeInTheDocument()
    expect(
      within(opponent).getByRole('button', { name: /^Discard pile: 2 cards/ }),
    ).toBeInTheDocument()

    // Tapping a pile lists its cards; a card there opens a close-up on top.
    fireEvent.click(within(opponent).getByRole('button', { name: /^Discard pile/ }))
    const list = screen.getByRole('dialog', { name: 'Discard pile (2)' })
    fireEvent.click(within(list).getByRole('button', { name: 'ASC 184' }))
    expect(screen.getByRole('dialog', { name: 'ASC 184' })).toBeInTheDocument()
    fireEvent.click(within(list).getByRole('button', { name: 'Close' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()

    // Revealing the starters highlights them on the board, with no strip of them in the
    // caption.
    fireEvent.change(slider, { target: { value: '9' } })
    expect(caption()).toMatch(/Reveal starting Pokémon/)
    expect(screen.queryByRole('list', { name: 'Looked at or revealed' })).not.toBeInTheDocument()
    expect(
      within(opponent).getByRole('button', { name: /^Active: ASC 16.*changed by this action/ }),
    ).toBeInTheDocument()

    // The opponent's hand strip opens the list.
    fireEvent.click(within(opponent).getByRole('button', { name: /^Hand: \d+ cards/ }))
    expect(screen.getByRole('dialog', { name: /^Hand \(\d+\)$/ })).toBeInTheDocument()
  })

  it('switches to a branch and shows an all-seeing record as one player', async () => {
    renderReplay()
    await openSample(/Solver turn 1/)
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    fireEvent.click(within(log).getByRole('button', { name: /Lillie/ }))
    expect(within(log).getByRole('button', { name: /Back to the main line/ })).toBeInTheDocument()

    expect(screen.getByRole('region', { name: 'Player 1' })).toBeInTheDocument()
    fireEvent.change(screen.getByLabelText('Viewpoint'), { target: { value: '1' } })
    expect(screen.getByRole('region', { name: 'You' })).toBeInTheDocument()
  })

  it('shows an all-seeing record as Both players: hands face up, each side as its owner knew it', async () => {
    renderReplay()
    await openSample(/Solver turn 1/)
    const slider = await screen.findByRole('slider', { name: 'Action' })
    const menu = screen.getByLabelText('Viewpoint')
    expect(
      within(menu)
        .getAllByRole('option')
        .map((o) => o.textContent),
    ).toEqual(['Both players', 'Player 1', 'Player 2'])
    // After Player 1's first draw (action 6). No one has searched a deck: Player 1's six
    // prizes are face down although the record names them, and the hand is face up.
    fireEvent.change(slider, { target: { value: '6' } })
    const p1 = screen.getByRole('region', { name: 'Player 1' })
    const hand = within(within(p1).getByRole('list', { name: 'Hand' })).getAllByRole('button')
    expect(hand).toHaveLength(7)
    expect(hand.filter((c) => /unknown card/.test(c.getAttribute('aria-label')!))).toEqual([])
    fireEvent.click(within(p1).getByRole('button', { name: 'Prizes: 6 cards' }))
    // Before their first search, the prize list is Not seen yet (7 opening cards and the draw
    // seen): none known in the prizes.
    const prizes = screen.getByRole('dialog', { name: 'Not seen yet' })
    expect(prizes).toHaveTextContent('52 cards: 46 in your deck, 6 in your prizes')
    expect(within(prizes).queryByText(/Known in your prizes/)).not.toBeInTheDocument()
    fireEvent.click(within(prizes).getByRole('button', { name: 'Close' }))
    // Nor does the log name them when they're set out (action 4).
    fireEvent.change(slider, { target: { value: '4' } })
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log.querySelector('[aria-current="step"] .log-changes')!.textContent).toMatch(
      /^From the deck to Prizes: [^A-Z]*$/,
    )
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))
    fireEvent.change(slider, { target: { value: '6' } })

    // Each side's deck and prize lists match that side's own viewpoint.
    const lists = (side: string) => {
      const area = screen.getByRole('region', { name: side })
      return [/^Deck:/, /^Prizes:/].map((pile) => {
        fireEvent.click(within(area).getByRole('button', { name: pile }))
        const dialog = screen.getByRole('dialog')
        const text = dialog.textContent
        fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
        return text
      })
    }
    const both = [lists('Player 1'), lists('Player 2')]
    fireEvent.change(menu, { target: { value: '0' } })
    expect(lists('You')).toEqual(both[0])
    fireEvent.change(menu, { target: { value: '1' } })
    expect(lists('You')).toEqual(both[1])
  })

  it('opens the engine sample: setup against the placeholder, evolving, retreating, attacking', async () => {
    renderReplay()
    await openSample(/Passive opponent: evolve, retreat, attack/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    expect(caption()).toMatch(/coin flip/)
    fireEvent.keyDown(window, { key: 'End' })
    expect(caption()).toMatch(/End turn/)
    // Makuhita's Corkscrew Punch: 10 damage on the placeholder, which is never Knocked Out.
    const opponent = screen.getByRole('region', { name: 'Player 2' })
    expect(
      within(opponent).getByRole('button', { name: /^Active: Opponent's Pokémon, 10 damage/ }),
    ).toBeInTheDocument()
    expect(within(opponent).getByRole('button', { name: 'Prizes: 6 cards' })).toBeInTheDocument()
    const you = screen.getByRole('region', { name: 'Player 1' })
    expect(within(you).getByRole('button', { name: 'Prizes: 6 cards' })).toBeInTheDocument()
    // Back past the opponent's turn and the end of yours: the attack.
    for (let i = 0; i < 3; i++) fireEvent.keyDown(window, { key: 'ArrowLeft' })
    // The test card data has no Makuhita (MEG 72), so the caption names the print.
    expect(caption()).toMatch(/^Player 1: MEG 72 attacks/)
    // Before it: Riolu evolved into Mega Lucario ex, and Solrock retreated for Makuhita.
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(
      within(log).getByRole('button', { name: /Evolve MEG 76 into MEG 77/ }),
    ).toBeInTheDocument()
    expect(
      within(log).getByRole('button', { name: /Retreat MEG 75; MEG 72 goes Active/ }),
    ).toBeInTheDocument()
  })

  it('reports pasted text that is not a Study, and a log in the wrong box', async () => {
    renderReplay()
    const zone = await screen.findByRole('region', { name: 'Paste a Study' })
    fireEvent.change(within(zone).getByLabelText('Study'), { target: { value: '{' } })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    expect(within(zone).getByText(/Not a Study/)).toBeInTheDocument()

    const live = screen.getByRole('region', { name: 'PTCG Live log' })
    fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
      target: { value: '{"format": "porytools-game"}' },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    expect(within(live).getByText(/paste it under Paste a Study/)).toBeInTheDocument()
  })

  it('refuses a Study code of a version it does not know, and opens nothing', async () => {
    renderReplay()
    const zone = await screen.findByRole('region', { name: 'Paste a Study' })
    const code = LZString.compressToEncodedURIComponent(
      JSON.stringify({ format: 'porytools-study', version: 99, record: {} }),
    )
    fireEvent.change(within(zone).getByLabelText('Study'), { target: { value: code } })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    expect(within(zone).getByText(/newer version/)).toBeInTheDocument()
    expect(screen.queryByRole('slider', { name: 'Action' })).toBeNull()
    expect(localStorage.getItem('porytools.replay.session')).toBeNull()
  })

  it('copies the Study, starts over at once, and gets the same Study back by pasting', async () => {
    let copied = ''
    vi.stubGlobal('navigator', {
      clipboard: {
        writeText: (t: string) => {
          copied = t
          return Promise.resolve()
        },
      },
    })
    renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    expect(screen.queryByRole('button', { name: 'Paste a Study' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Copy Study' }))
    expect(await screen.findByRole('button', { name: 'Copied' })).toBeInTheDocument()
    expect(copied).not.toMatch(/^\s*\{/)
    const first = caption()
    const code = copied

    // No goals or notes: nothing to lose, so no confirm.
    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    expect(screen.queryByRole('dialog')).toBeNull()
    const zone = await screen.findByRole('region', { name: 'Paste a Study' })
    fireEvent.change(within(zone).getByLabelText('Study'), { target: { value: code } })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    await screen.findByRole('slider', { name: 'Action' })
    expect(caption()).toBe(first)
    copied = ''
    fireEvent.click(screen.getByRole('button', { name: 'Copy Study' }))
    await screen.findByRole('button', { name: 'Copied' })
    expect(copied).toBe(code)
  })

  it('keeps the open Study across visits until Start over', async () => {
    const { unmount } = renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    unmount()

    renderReplay()
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    expect(screen.getByRole('region', { name: 'Paste a Study' })).toBeInTheDocument()
    expect(localStorage.getItem('porytools.replay.session')).toBeNull()
  })
})

describe('notes', () => {
  const stubClipboard = () => {
    const box = { text: '' }
    vi.stubGlobal('navigator', {
      clipboard: {
        writeText: (t: string) => {
          box.text = t
          return Promise.resolve()
        },
      },
    })
    return box
  }

  /** The log is a sheet over the board in the narrow test window. */
  const openLog = () => {
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    return screen.getByRole('dialog', { name: 'Log' })
  }
  const closeLog = () =>
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Log' })).getByRole('button', { name: 'Close' }),
    )

  /** Opens the Live sample at action 1 and writes a note there, leaving the log open. */
  async function addNote(text: string) {
    renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    openLog()
    fireEvent.click(screen.getByRole('button', { name: 'Add note' }))
    fireEvent.change(screen.getByLabelText('Note'), { target: { value: text } })
    fireEvent.click(screen.getByRole('button', { name: 'Save note' }))
  }

  it('adds a note under its log entry, edits it and deletes it', async () => {
    await addNote('Should have gone second')
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(within(log).getByText('Should have gone second')).toBeInTheDocument()
    expect(within(log).getByRole('img', { name: 'Has a note' })).toBeInTheDocument()
    expect(document.querySelectorAll('.tl-mark.note')).toHaveLength(1)

    // Always visible, even when the entry is not the current one.
    fireEvent.keyDown(window, { key: 'Home' })
    expect(within(log).getByText('Should have gone second')).toBeInTheDocument()

    fireEvent.click(within(log).getByRole('button', { name: 'Edit note' }))
    fireEvent.change(screen.getByLabelText('Note'), { target: { value: 'Fine to go first' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save note' }))
    expect(within(log).queryByText('Should have gone second')).toBeNull()
    expect(within(log).getByText('Fine to go first')).toBeInTheDocument()

    fireEvent.click(within(log).getByRole('button', { name: 'Delete note' }))
    expect(within(log).queryByText('Fine to go first')).toBeNull()
    expect(document.querySelectorAll('.tl-mark.note')).toHaveLength(0)
    expect(within(log).queryByRole('img', { name: 'Has a note' })).toBeNull()
  })

  it('takes no more than the limit and shows the count near it', async () => {
    renderReplay()
    await openSample(/PTCG Live game/)
    await screen.findByRole('slider', { name: 'Action' })
    fireEvent.click(screen.getByRole('button', { name: 'Next action' }))
    openLog()
    fireEvent.click(screen.getByRole('button', { name: 'Add note' }))
    const box = screen.getByLabelText('Note')
    expect(box).toHaveAttribute('maxlength', '500')
    expect(screen.queryByText(/\/500/)).toBeNull()
    fireEvent.change(box, { target: { value: 'x'.repeat(460) } })
    expect(screen.getByText('460/500')).toBeInTheDocument()
  })

  it('survives Copy Study then paste, and a reload', async () => {
    const copied = stubClipboard()
    await addNote('Keep this')
    closeLog()
    fireEvent.click(screen.getByRole('button', { name: 'Copy Study' }))
    await screen.findByRole('button', { name: 'Copied' })
    const code = copied.text

    // A reload keeps it.
    cleanup()
    renderReplay()
    await screen.findByRole('slider', { name: 'Action' })
    openLog()
    expect(screen.getByText('Keep this')).toBeInTheDocument()
    closeLog()

    // Start over asks first now, with the wording, and Cancel keeps the Study.
    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    const dialog = screen.getByRole('dialog', { name: 'Start over' })
    expect(
      within(dialog).getByText('This closes the Study. Copy it first to keep it.'),
    ).toBeInTheDocument()
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Start over' })).getByRole('button', {
        name: 'Start over',
      }),
    )

    const zone = await screen.findByRole('region', { name: 'Paste a Study' })
    fireEvent.change(within(zone).getByLabelText('Study'), { target: { value: code } })
    fireEvent.click(within(zone).getByRole('button', { name: 'Open' }))
    await screen.findByRole('slider', { name: 'Action' })
    openLog()
    expect(screen.getByText('Keep this')).toBeInTheDocument()
  })

  it('offers no Add note on a branch', async () => {
    renderReplay()
    await openSample(/Solver turn 1/)
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    fireEvent.click(within(log).getByRole('button', { name: /Lillie/ }))
    // Every entry after the branch point is off the main line; none can take a note.
    const entries = Array.from(log.querySelectorAll('.log-entry'))
    const onBranch = entries.filter((e) => e.closest('li')?.querySelector('.log-branch'))
    expect(onBranch.length).toBeGreaterThan(0)
    for (const e of onBranch) expect(within(e as HTMLElement).queryByText('Add note')).toBeNull()
  })
})
