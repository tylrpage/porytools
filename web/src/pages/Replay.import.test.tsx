// The Live log import flow on /replay, with the real card data (the importer needs every
// card the sample log names). A file of its own, since the card data loads once per file.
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
    vi.fn(async () => new Response(cardsJson)),
  )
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
    const prizes = screen.getByRole('dialog', { name: 'Your prize cards' })
    expect(within(prizes).getAllByRole('button', { name: /you took it$/ })).toHaveLength(5)
    fireEvent.click(within(prizes).getByRole('button', { name: 'Unknown prize. Fill it in' }))
    const choose = screen.getByRole('dialog', { name: 'What was this prize?' })
    expect(within(choose).queryByRole('button', { name: /^Rabsca/ })).not.toBeInTheDocument()
    fireEvent.click(within(choose).getByRole('button', { name: /^Switch/ }))
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    const filled = screen.getByRole('dialog', { name: 'Your prize cards' })
    expect(within(filled).getByRole('button', { name: /^Switch.*filled in$/ })).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Unknown prize. Fill it in' })).toBeNull()

    // Report a problem is always there.
    fireEvent.click(within(filled).getByRole('button', { name: 'Hide' }))
    fireEvent.click(within(banner).getByRole('button', { name: 'Report a problem' }))
    const report = screen.getByRole('dialog', { name: 'Report a problem' })
    expect(within(report).getByRole('button', { name: 'Copy bug report' })).toBeInTheDocument()
    expect(within(report).queryByRole('link')).toBeNull()
    fireEvent.click(within(report).getByRole('button', { name: 'Close' }))

    fireEvent.click(within(banner).getByRole('button', { name: 'Finish' }))
    expect(await screen.findByRole('button', { name: 'Copy record' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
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

    // The prize question first; skip it.
    const prizeBanner = await screen.findByRole('region', { name: 'Import question' })
    expect(prizeBanner).toHaveTextContent('What were your prize cards?')
    fireEvent.click(within(prizeBanner).getByRole('button', { name: 'Next' }))

    // A print question: the banner, and the options in a dialog.
    // Each question remounts the viewer, so the banner is found again each time.
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent('Which Applin was it?')
    expect(banner()).toHaveTextContent(/2 of \d/)
    const next = () => within(banner()).getByRole('button', { name: /^(Next|Finish)$/ })
    expect(next()).toBeDisabled()
    const options = screen.getByRole('dialog', { name: 'Which Applin was it?' })
    fireEvent.click(within(options).getAllByRole('button', { name: /^Applin/ })[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // Back keeps the first answer.
    expect(banner()).toHaveTextContent(/3 of \d/)
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    expect(banner()).toHaveTextContent(/2 of \d/)
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // The rest: Show options brings the dialog back after it was hidden.
    while (screen.queryByRole('region', { name: 'Import question' })) {
      if (!screen.queryByRole('dialog'))
        fireEvent.click(within(banner()).getByRole('button', { name: 'Show options' }))
      const dialog = screen.getByRole('dialog', { name: 'Which Applin was it?' })
      fireEvent.click(within(dialog).getAllByRole('button', { name: /^Applin/ })[0])
      fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
      fireEvent.click(next())
    }

    // Finished: the normal viewer, with Copy record.
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Copy record' })).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'End' })
    expect(document.querySelector('.caption')!.textContent).toMatch(/Game over/)
  })
})
