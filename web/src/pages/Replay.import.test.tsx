// The Live log import flow on /replay, with the real card data (the importer needs every
// card the sample log names). A file of its own, since the card data loads once per file.
import { cleanup, fireEvent, render, screen, within } from '@testing-library/react'
import { MemoryRouter } from 'react-router'
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest'
import App from '../App.tsx'
import { fixtureFetch } from '../cards/fixture.ts'
import { loadSolver } from '../game/solver.ts'
import wasmDataUrl from '../game/wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import venusaurLog from '../../../solver/tests/fixtures/live/venusaur-solar-transfer.txt?raw'
import venusaurDeck from '../../../solver/tests/fixtures/live/venusaur-solar-transfer.deck.txt?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

beforeEach(() => {
  localStorage.clear()
  vi.stubGlobal('fetch', vi.fn(fixtureFetch(cardsJson)))
})

const renderReplay = () =>
  render(
    <MemoryRouter initialEntries={['/replay']}>
      <App />
    </MemoryRouter>,
  )

/** Loads a sample from a zone's Sample dropdown. */
const pickSample = (zone: HTMLElement, name: RegExp) => {
  const select = within(zone).getByRole('combobox', { name: 'Sample' }) as HTMLSelectElement
  const option = within(select).getByRole('option', { name }) as HTMLOptionElement
  fireEvent.change(select, { target: { value: option.value } })
}

/** Festival Lead: the log shows you taking five prizes; fill in the sixth as Switch. Your
 *  first deck search is the Ultra Ball on your turn 1. */
async function importFestivalLead() {
  renderReplay()
  const live = await screen.findByRole('region', { name: 'PTCG Live log' })
  pickSample(live, /Festival Lead/)
  fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
  const banner = await screen.findByRole('region', { name: 'Import question' })
  fireEvent.click(screen.getByRole('button', { name: 'Unknown prize. Fill it in' }))
  const choose = screen.getByRole('region', { name: 'What was this prize?' })
  fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
  fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
  fireEvent.click(within(banner).getByRole('button', { name: 'Finish' }))
  await screen.findByRole('button', { name: 'Copy Study' })
}

describe('Live log import', () => {
  it('imports the sample as played: only the prize question, then the record', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /Festival Lead/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

    // The prize question: five taken face up, one unknown to fill in.
    const banner = await screen.findByRole('region', { name: 'Import question' })
    expect(banner).toHaveTextContent('What were your prize cards?')
    expect(banner).toHaveTextContent('1 of 1')
    const prizes = screen.getByRole('region', { name: 'Your prize cards' })
    expect(within(prizes).getAllByRole('button', { name: /you took it$/ })).toHaveLength(5)
    fireEvent.click(within(prizes).getByRole('button', { name: 'Unknown prize. Fill it in' }))
    const choose = screen.getByRole('region', { name: 'What was this prize?' })
    expect(within(choose).queryByRole('button', { name: /^Rabsca/ })).not.toBeInTheDocument()
    fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    const filled = screen.getByRole('region', { name: 'Your prize cards' })
    expect(within(filled).getByRole('button', { name: /^Switch.*filled in$/ })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Unknown prize. Fill it in' })).toBeNull()

    // The board, with your prizes outlined, and back.
    fireEvent.click(within(banner).getByRole('button', { name: 'Show board' }))
    expect(screen.queryByRole('region', { name: 'Your prize cards' })).toBeNull()
    expect(
      screen.getByRole('button', { name: /^Prizes: 1 card, in question$/ }),
    ).toBeInTheDocument()
    fireEvent.click(within(banner).getByRole('button', { name: 'Show question' }))
    expect(screen.getByRole('region', { name: 'Your prize cards' })).toBeInTheDocument()

    // Report a problem is always there.
    fireEvent.click(within(banner).getByRole('button', { name: 'Report a problem' }))
    const report = screen.getByRole('dialog', { name: 'Report a problem' })
    expect(within(report).getByRole('button', { name: 'Copy bug report' })).toBeInTheDocument()
    expect(within(report).queryByRole('link')).toBeNull()
    fireEvent.click(within(report).getByRole('button', { name: 'Close' }))

    fireEvent.click(within(banner).getByRole('button', { name: 'Finish' }))
    expect(await screen.findByRole('button', { name: 'Copy Study' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
  })

  it('asks before Start over closes an import in progress', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /Festival Lead/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await screen.findByRole('region', { name: 'Import question' })

    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    const dialog = screen.getByRole('dialog', { name: 'Start over' })
    expect(dialog).toHaveTextContent('This closes the import. Your answers so far will be lost.')
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }))
    expect(screen.queryByRole('dialog', { name: 'Start over' })).toBeNull()
    expect(screen.getByRole('region', { name: 'Import question' })).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'Start over' }))
    fireEvent.click(
      within(screen.getByRole('dialog', { name: 'Start over' })).getByRole('button', {
        name: 'Start over',
      }),
    )
    expect(await screen.findByRole('region', { name: 'PTCG Live log' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Import question' })).toBeNull()
  })

  describe('Change answers keeps notes with their actions', () => {
    const saved = () => JSON.parse(localStorage.getItem('porytools.replay.session')!)
    const openLog = () => {
      fireEvent.click(screen.getByRole('button', { name: 'Log' }))
      return screen.getByRole('dialog', { name: 'Log' })
    }
    /** Finishes the import, takes a note at the end of the game, and presses Change answers. */
    async function noteThenChange() {
      await importFestivalLead()
      fireEvent.keyDown(window, { key: 'End' })
      fireEvent.click(within(openLog()).getByRole('button', { name: 'Add note' }))
      fireEvent.change(screen.getByLabelText('Note'), { target: { value: 'Last prize' } })
      fireEvent.click(screen.getByRole('button', { name: 'Save note' }))
      fireEvent.click(
        within(screen.getByRole('dialog', { name: 'Log' })).getByRole('button', { name: 'Close' }),
      )
      const last = saved().notes[0].node as number
      fireEvent.click(screen.getByRole('button', { name: 'Change answers' }))
      await screen.findByRole('region', { name: 'Import question' })
      return last
    }
    /** Reopens the page on a changed session, as a reload would. */
    const reopen = (change: (session: any) => void) => {
      const session = saved()
      change(session)
      localStorage.setItem('porytools.replay.session', JSON.stringify(session))
      cleanup()
      renderReplay()
    }

    it('moves a note to its action, not to its old node number', async () => {
      const last = await noteThenChange()
      expect(saved().anchors.notes).toHaveLength(1)
      // As if the rebuilt record numbered its nodes differently: the note sits at 0 now, and
      // only its anchor says which action it belongs to.
      reopen((s) => (s.notes[0].node = 0))
      fireEvent.click(await screen.findByRole('button', { name: 'Finish' }))
      await screen.findByRole('button', { name: 'Copy Study' })
      expect(saved().notes).toEqual([{ node: last, text: 'Last prize' }])
      expect(saved().anchors).toBeUndefined()
    })

    it('warns before Finish which notes will be deleted, and Finish deletes them', async () => {
      await noteThenChange()
      reopen((s) => (s.anchors.notes[0] = { turn: 99, sig: 'nothing', nth: 0, same: 0 }))
      await screen.findByRole('region', { name: 'Import question' })
      expect(screen.getByText(/Finishing will delete 1 note: .Last prize./)).toBeInTheDocument()
      fireEvent.click(screen.getByRole('button', { name: 'Finish' }))
      await screen.findByRole('button', { name: 'Copy Study' })
      expect(saved().notes).toEqual([])
    })

    it('goes back with the warning when the final record loses what was not warned about', async () => {
      await noteThenChange()
      // Finished straight from a record that kept the note, but the final one doesn't.
      reopen((s) => {
        s.anchors.notes[0] = { turn: 99, sig: 'nothing', nth: 0, same: 0 }
        s.stage = 'done'
      })
      await screen.findByRole('region', { name: 'Import question' })
      expect(screen.getByText(/Finishing will delete 1 note: .Last prize./)).toBeInTheDocument()
      expect(saved().notes).toHaveLength(1)
      fireEvent.click(screen.getByRole('button', { name: 'Finish' }))
      await screen.findByRole('button', { name: 'Copy Study' })
      expect(saved().notes).toEqual([])
    })

    it('has no warning when every note finds its action', async () => {
      await noteThenChange()
      expect(screen.queryByText(/Finishing will delete/)).toBeNull()
    })
  })

  it('loads each Live sample from the dropdown', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    const value = (label: string) =>
      (within(live).getByLabelText(label) as HTMLTextAreaElement).value
    pickSample(live, /Mega Lucario/)
    expect(value('PTCG Live log')).toMatch(/Mega Lucario ex used Mega Brave/)
    expect(value('Your decklist')).toMatch(/Mega Lucario ex MEG 77/)
    expect(within(live).getByRole('combobox', { name: 'Sample' })).toHaveValue('')
    pickSample(live, /Festival Lead/)
    expect(value('Your decklist')).toMatch(/Grookey TWM 14/)
  })

  it('asks each question, then opens the record', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /Festival Lead/)
    const value = (label: string) =>
      (within(live).getByLabelText(label) as HTMLTextAreaElement).value
    expect(value('PTCG Live log')).toMatch(/^Setup/)
    expect(value('Your decklist')).toMatch(/Grookey TWM 14/)
    // One Applin with different text, so the log can't tell which Applin was which.
    fireEvent.change(within(live).getByLabelText('Your decklist'), {
      target: {
        value: value('Your decklist').replace('4 Applin PRE 9', '3 Applin PRE 9\n1 Applin TWM 126'),
      },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

    // A print question: the banner, and the options in the board's place.
    // Each question remounts the viewer, so the banner is found again each time.
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent('Which Applin was it?')
    expect(banner()).toHaveTextContent(/1 of \d/)
    const next = () => within(banner()).getByRole('button', { name: /^(Next|Finish)$/ })
    expect(next()).toBeDisabled()
    const panel = () => screen.getByRole('region', { name: 'Which Applin was it?' })
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Applin/ })[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(within(panel()).getByRole('button', { name: /, your pick$/ })).toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // The board instead of the options, with where the Applin in question is (the deck it's
    // drawn from) outlined.
    expect(banner()).toHaveTextContent(/2 of \d/)
    fireEvent.click(within(banner()).getByRole('button', { name: 'Show board' }))
    expect(screen.queryByRole('region', { name: 'Which Applin was it?' })).toBeNull()
    expect(
      screen.getAllByRole('button', { name: /^Deck: \d+ cards, in question$/ }).length,
    ).toBeGreaterThan(0)

    // Back keeps the first answer, and opens on the options again.
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    expect(banner()).toHaveTextContent(/1 of \d/)
    expect(panel()).toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // The rest.
    while (!banner().textContent!.includes('What were your prize cards?')) {
      fireEvent.click(within(panel()).getAllByRole('button', { name: /^Applin/ })[0])
      fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
      fireEvent.click(next())
    }

    // The prize question last, on the whole game; skip it.
    expect(within(banner()).getByRole('button', { name: 'Finish' })).toBeEnabled()
    expect(screen.getByRole('region', { name: 'Your prize cards' })).toBeInTheDocument()
    fireEvent.click(within(banner()).getByRole('button', { name: 'Show board' }))
    expect(document.querySelector('.caption')!.textContent).toMatch(/Game over/)
    fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))

    // Finished: the normal viewer, with Copy Study.
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Copy Study' })).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'End' })
    expect(document.querySelector('.caption')!.textContent).toMatch(/Game over/)
  })

  it('asks whose Energy moved on the board: only the Pokémon it could have come from', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    fireEvent.change(within(live).getByLabelText('PTCG Live log'), {
      target: { value: venusaurLog },
    })
    fireEvent.change(within(live).getByLabelText('Your decklist'), {
      target: { value: venusaurDeck },
    })
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

    const prompt = 'Which Pokémon was Basic Grass Energy moved from?'
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent(prompt)
    expect(banner()).toHaveTextContent(/1 of \d/)
    // Asked on the board: no options panel, nothing to switch to.
    expect(screen.queryByRole('region', { name: prompt })).toBeNull()
    expect(within(banner()).queryByRole('button', { name: 'Show board' })).toBeNull()

    // The options are Teal Mask Ogerpon ex holding the Energy; Mega Venusaur ex isn't one.
    const options = () => screen.getAllByRole('button', { name: /, an option to pick$/ })
    expect(options().length).toBeGreaterThanOrEqual(2)
    for (const o of options()) expect(o).toHaveAccessibleName(/^Bench: Teal Mask Ogerpon ex/)
    const venusaur = screen.getByRole('button', { name: /^Active: Mega Venusaur ex/ })
    expect(venusaur).not.toHaveAccessibleName(/an option to pick|your pick/)
    fireEvent.click(venusaur)
    expect(screen.queryByRole('button', { name: 'Confirm' })).toBeNull()
    fireEvent.click(screen.getByRole('button', { name: 'Close' }))

    // Tapping an option and confirming answers it.
    const next = () => within(banner()).getByRole('button', { name: /^(Next|Finish)$/ })
    expect(next()).toBeDisabled()
    fireEvent.click(options()[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.getByRole('button', { name: /, your pick$/ })).toHaveAccessibleName(
      /^Bench: Teal Mask Ogerpon ex/,
    )
    expect(next()).toBeEnabled()
  })

  it("asks the opponent's prints first, picking one or more", async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /Mega Lucario/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

    const prompt = 'Which Charcadet prints did the opponent play?'
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent(prompt)
    expect(banner()).toHaveTextContent(/1 of \d/)
    const next = () => within(banner()).getByRole('button', { name: 'Next' })
    expect(next()).toBeDisabled()

    // A tap opens the close-up; its button adds the print, and again removes it.
    const panel = () => screen.getByRole('region', { name: prompt })
    const options = within(panel()).getAllByRole('button', { name: /^Charcadet/ })
    expect(options).toHaveLength(5)
    fireEvent.click(options[0])
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(within(panel()).getAllByRole('button', { name: /, picked$/ })).toHaveLength(1)
    expect(next()).toBeEnabled()
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Charcadet/ })[1])
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    fireEvent.click(within(panel()).getAllByRole('button', { name: /^Charcadet/ })[1])
    fireEvent.click(screen.getByRole('button', { name: 'Remove' }))
    expect(within(panel()).getAllByRole('button', { name: /, picked$/ })).toHaveLength(1)

    // One print settles every Charcadet: the next question is about something else.
    fireEvent.click(next())
    expect(banner()).toHaveTextContent(/2 of \d/)
    expect(banner()).not.toHaveTextContent('Charcadet')
  })
  it('checks the prints you pick against the whole game, and lists them newest first', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /dialogs/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

    const prompt = 'Which Charcadet prints did the opponent play?'
    const banner = await screen.findByRole('region', { name: 'Import question' })
    expect(banner).toHaveTextContent(prompt)
    const next = () => within(banner).getByRole('button', { name: 'Next' })
    const panel = () => screen.getByRole('region', { name: prompt })
    const option = (label: string) =>
      within(panel()).getByRole('button', { name: new RegExp(`^Charcadet \\(${label}\\)`) })
    const labels = within(panel())
      .getAllByRole('button', { name: /^Charcadet/ })
      .map((b) => /\(([^)]+)\)/.exec(b.getAttribute('aria-label')!)![1])
    // Newest set first (Phantasmal Flames before Surging Sparks before Stellar Crown).
    expect(labels.indexOf('PFL 19')).toBeLessThan(labels.indexOf('SSP 32'))
    expect(labels.indexOf('SSP 32')).toBeLessThan(labels.indexOf('SCR 29'))

    // Cosmic Beam's 70 damage Knocked Out a Charcadet, so an 80 HP print alone can't be it.
    fireEvent.click(option('SSP 33'))
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(next()).toBeDisabled()
    expect(panel()).toHaveTextContent("The game doesn't fit with only these")
    fireEvent.click(option('SSP 32'))
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    expect(next()).toBeEnabled()
    expect(panel()).not.toHaveTextContent("The game doesn't fit")
  })

  it('skips a question with the first options that make a valid game', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /dialogs/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    const prompt = 'Which Charcadet prints did the opponent play?'
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    const skip = () => within(banner()).getByRole('button', { name: 'Skip' })
    expect(skip()).toHaveAccessibleDescription(/first options that make a valid game/)
    const shown = within(screen.getByRole('region', { name: prompt }))
      .getAllByRole('button', { name: /^Charcadet/ })
      .map((b) => b.getAttribute('aria-label')!)

    // Prints: the first one shown, then the next ones until the game fits; then on.
    fireEvent.click(skip())
    expect(banner()).toHaveTextContent(/2 of \d/)
    expect(banner()).not.toHaveTextContent('Charcadet')
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    const picked = within(screen.getByRole('region', { name: prompt }))
      .getAllByRole('button', { name: /, picked$/ })
      .map((b) => b.getAttribute('aria-label')!.replace(', picked', ''))
    expect(picked).toEqual(shown.slice(0, picked.length))
    expect(within(banner()).getByRole('button', { name: 'Next' })).toBeEnabled()

    // A card question: its first option, then on.
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    const at = Number(/(\d+) of \d+/.exec(banner().textContent!)![1])
    fireEvent.click(skip())
    expect(banner()).toHaveTextContent(new RegExp(`${at + 1} of \\d+|What were your prize cards`))
  })

  it('shows your prizes face down until your first deck search', async () => {
    await importFestivalLead()

    const caption = () => document.querySelector('.caption')!.textContent!
    const you = () => screen.getByRole('region', { name: 'You' })
    const opponent = () => screen.getByRole('region', { name: 'Opponent' })
    /** The names in a player's prize list, and whether it mentions order (prizes have none). */
    const prizeList = (area: HTMLElement) => {
      fireEvent.click(within(area).getByRole('button', { name: /^Prizes: / }))
      const list = screen.getByRole('dialog')
      const names = within(list)
        .getAllByRole('button', { name: /^(\d+ × )?\w/ })
        .map((b) => b.getAttribute('aria-label'))
        .filter((n) => n !== 'Close')
      const orderNotKnown = within(list).queryByText('Order not known') !== null
      fireEvent.click(within(list).getByRole('button', { name: 'Close' }))
      return { names, orderNotKnown }
    }

    // Setting them out names none, in the log either.
    fireEvent.keyDown(window, { key: 'Home' })
    while (!caption().includes('Set out Prize cards'))
      fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.click(screen.getByRole('button', { name: 'Log' }))
    const log = screen.getByRole('dialog', { name: 'Log' })
    expect(log).toHaveTextContent('Prizes: 6 unknown cards')
    expect(log).not.toHaveTextContent(/Prizes: (Dipplin|Thwackey|Switch|Sacred Ash|Lillie)/)
    fireEvent.click(within(log).getByRole('button', { name: 'Close' }))

    while (!caption().includes('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.keyDown(window, { key: 'ArrowLeft' })
    // Before it, your prize list is Not seen yet: no prize face up.
    expect(prizeList(you()).names).not.toContain('6 × Unknown')

    fireEvent.keyDown(window, { key: 'ArrowRight' })
    const after = prizeList(you())
    expect(after.orderNotKnown).toBe(false)
    expect([...after.names].sort()).toEqual(
      ['Dipplin', "Lillie's Determination", 'Sacred Ash', 'Switch', '2 × Thwackey'].sort(),
    )
    expect(prizeList(opponent())).toEqual({ names: ['6 × Unknown'], orderNotKnown: false })
  })

  it('lists your deck and prizes as Not seen yet until your first deck search', async () => {
    await importFestivalLead()
    const caption = () => document.querySelector('.caption')!.textContent!
    const you = () => screen.getByRole('region', { name: 'You' })
    /** A pile's list: its title, section headings and lines, and card names. */
    const list = (button: RegExp) => {
      fireEvent.click(within(you()).getByRole('button', { name: button }))
      const dialog = screen.getByRole('dialog')
      const out = {
        title: within(dialog).getByRole('heading', { level: 2 }).textContent,
        headings: within(dialog)
          .queryAllByRole('heading', { level: 3 })
          .map((h) => h.textContent),
        lines: [...dialog.querySelectorAll('.list-line')].map((p) => p.textContent),
        names: within(dialog)
          .getAllByRole('button', { name: /^(\d+ × )?\w/ })
          .map((b) => b.getAttribute('aria-label'))
          .filter((n) => n !== 'Close'),
      }
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
      return out
    }

    // Just before the Ultra Ball: 8 cards in your opening hand (one for the opponent's
    // mulligan) and Grookey drawn: 51 cards in your deck or prizes.
    fireEvent.keyDown(window, { key: 'Home' })
    while (!caption().includes('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.keyDown(window, { key: 'ArrowLeft' })
    const deck = list(/^Deck: /)
    expect(deck.title).toBe('Not seen yet')
    expect(deck.headings).toEqual([])
    // No known top or bottom: the order not being known goes without saying.
    expect(deck.lines).toEqual(['51 cards: 45 in your deck, 6 in your prizes'])
    // Your opening hand had 1 of 4 Lillie's Determination; the Switch is a prize, unseen.
    expect(deck.names).toContain("3 × Lillie's Determination")
    expect(deck.names).toContain('Switch')
    // The prize list shows the same group.
    expect(list(/^Prizes: /)).toEqual(deck)

    // From the search on, the deck and the prizes are known, each under one title.
    fireEvent.keyDown(window, { key: 'ArrowRight' })
    const known = list(/^Deck: /)
    expect(known.title).toBe('Known in your deck (44)')
    expect(known.headings).toEqual([])
    expect(known.lines).toEqual([])
    expect(known.names).not.toContain('Switch')
    const prized = list(/^Prizes: /)
    expect(prized.title).toBe('Known in your prizes (6)')
    expect(prized.lines).toEqual([])
    expect(prized.names).toContain('Switch')
  })

  it('after your first deck search, counts prizes the log never names as Known in your deck', async () => {
    // Mega Lucario vs Ceruledge, the prize question skipped: the log names the 4 prizes you
    // took (Hariyama, Riolu, Ultra Ball, Basic Fighting Energy), never the other 2.
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    pickSample(live, /Mega Lucario/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    const charcadet = 'Which Charcadet prints did the opponent play?'
    expect(banner()).toHaveTextContent(charcadet)
    fireEvent.click(
      within(screen.getByRole('region', { name: charcadet })).getByRole('button', {
        name: /^Charcadet \(SSP 32\)/,
      }),
    )
    fireEvent.click(screen.getByRole('button', { name: 'Add' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    // The rest happen after your turn 2: any option that fits.
    while (!banner().textContent!.includes('What were your prize cards?'))
      fireEvent.click(within(banner()).getByRole('button', { name: 'Skip' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))
    await screen.findByRole('button', { name: 'Copy Study' })

    const caption = () => document.querySelector('.caption')!.textContent!
    const you = () => screen.getByRole('region', { name: 'You' })
    /** A pile's list: its title, each section's heading and lines, and card names. */
    const list = (button: RegExp) => {
      fireEvent.click(within(you()).getByRole('button', { name: button }))
      const dialog = screen.getByRole('dialog')
      const out = {
        title: within(dialog).getByRole('heading', { level: 2 }).textContent,
        sections: [...dialog.querySelectorAll('.list-section')].map((s) => ({
          heading: s.querySelector('h3')?.textContent,
          lines: [...s.querySelectorAll('.list-line')].map((l) => l.textContent),
          names: within(s as HTMLElement)
            .queryAllByRole('button')
            .map((b) => b.getAttribute('aria-label')),
        })),
      }
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
      return out
    }
    const yours = (text: string) => !caption().startsWith('Opponent') && caption().includes(text)

    // Your turn 2: the second Ultra Ball, then Cosmic Beam.
    fireEvent.keyDown(window, { key: 'Home' })
    while (!yours('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    fireEvent.keyDown(window, { key: 'ArrowRight' })
    while (!yours('Play Ultra Ball')) fireEvent.keyDown(window, { key: 'ArrowRight' })
    while (!yours('Cosmic Beam')) fireEvent.keyDown(window, { key: 'ArrowRight' })

    // 27 cards in your deck and your 2 unnamed prizes, one group: like the solver, the deck
    // counts the prizes the log never names as available.
    const deck = list(/^Deck: /)
    expect(deck.title).toBe('Known in your deck (29)')
    expect(deck.sections).toHaveLength(1)
    const [pool] = deck.sections
    expect(pool.heading).toBeUndefined()
    expect(pool.lines).toEqual(["Includes 2 prizes the log doesn't name"])
    expect(pool.names).toContain('5 × Basic Fighting Energy')
    expect(pool.names).toContain('2 × Mega Lucario ex')
    expect(pool.names).toContain('Hariyama')
    expect(JSON.stringify(deck)).not.toMatch(/Not seen yet|deck or prizes/)

    // Your prizes: one group, the 4 the log names face up and 2 face down.
    const prizes = list(/^Prizes: /)
    expect(prizes.title).toBe('Known in your prizes (6)')
    expect(prizes.sections).toHaveLength(1)
    expect(prizes.sections[0].lines).toEqual([])
    expect([...prizes.sections[0].names].sort()).toEqual(
      ['2 × Unknown', 'Basic Fighting Energy', 'Hariyama', 'Riolu', 'Ultra Ball'].sort(),
    )
  })

  it("lists what you knew of the opponent's deck: In their deck or hand, Seen this game", async () => {
    // Festival Lead: the opponent's mulligan shows Lillie's Determination, three Buddy-Buddy
    // Poffin, Basic Darkness Energy, Cyrano and Poké Pad, shuffled back. On their turn 1
    // they play Lillie's Determination, then Poké Pad finds N's Zorua, played to the Bench.
    await importFestivalLead()
    const caption = () => document.querySelector('.caption')!.textContent!
    const opponent = () => screen.getByRole('region', { name: 'Opponent' })
    const stepTo = (text: string) => {
      while (!caption().includes(text)) fireEvent.keyDown(window, { key: 'ArrowRight' })
    }
    /** The opponent's deck list: its title, and each section's heading, lines and names. */
    const deckList = () => {
      fireEvent.click(within(opponent()).getByRole('button', { name: /^Deck: / }))
      const dialog = screen.getByRole('dialog')
      const title = within(dialog).getByRole('heading', { level: 2 }).textContent
      const sections = [...dialog.querySelectorAll('.list-section')].map((s) => ({
        heading: s.querySelector('h3')?.textContent,
        lines: [...s.querySelectorAll('.list-line')].map((l) => l.textContent),
        names: within(s as HTMLElement)
          .queryAllByRole('button')
          .map((b) => b.getAttribute('aria-label'))
          .sort(),
      }))
      fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }))
      return { title, sections }
    }
    const group = (list: ReturnType<typeof deckList>, heading: string) =>
      list.sections.find((s) => s.heading === heading)?.names ?? []

    // Nothing known yet: only the count.
    fireEvent.keyDown(window, { key: 'Home' })
    expect(deckList()).toEqual({
      title: 'Deck (60)',
      sections: [{ heading: undefined, lines: [], names: [] }],
    })

    stepTo('Mulligan')
    const seven = [
      '3 × Buddy-Buddy Poffin',
      'Basic Darkness Energy',
      'Cyrano',
      "Lillie's Determination",
      'Poké Pad',
    ]
    const mulligan = deckList()
    expect(mulligan.title).toMatch(/^Deck \(\d+\)$/)
    expect(mulligan.sections).toEqual([
      { heading: 'In their deck or hand', lines: [], names: seven },
      { heading: 'Seen this game', lines: [], names: seven },
    ])

    stepTo("Opponent: Play Lillie's Determination")
    const afterLillie = deckList()
    expect(group(afterLillie, 'In their deck or hand')).not.toContain("Lillie's Determination")
    expect(group(afterLillie, 'Seen this game')).toContain("Lillie's Determination")

    // Poké Pad's search: N's Zorua face up in their hand strip and in the list.
    stepTo('Opponent: Play Poké Pad')
    expect(
      within(opponent()).getByRole('button', { name: /^Hand: .*N's Zorua/ }),
    ).toBeInTheDocument()
    expect(group(deckList(), 'In their deck or hand')).toContain("N's Zorua")
    stepTo("Opponent: Bench N's Zorua")
    const played = deckList()
    expect(group(played, 'In their deck or hand')).not.toContain("N's Zorua")
    expect(group(played, 'Seen this game')).toContain("N's Zorua")

    // Their prizes stay face down.
    fireEvent.click(within(opponent()).getByRole('button', { name: /^Prizes: / }))
    const prizes = screen.getByRole('dialog')
    expect(within(prizes).getByRole('button', { name: '6 × Unknown' })).toBeInTheDocument()
    fireEvent.click(within(prizes).getByRole('button', { name: 'Close' }))
  })
})
