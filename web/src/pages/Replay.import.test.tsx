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

describe('Live log import', () => {
  it('imports the sample as played: the log proves everything, so no questions', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    fireEvent.click(within(live).getByRole('button', { name: 'Sample' }))
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))
    expect(await screen.findByRole('button', { name: 'Copy record' })).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
  })

  it('asks each question, then opens the record', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    fireEvent.click(within(live).getByRole('button', { name: 'Sample' }))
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

    // A print question: the banner, and the options in a dialog.
    // Each question remounts the viewer, so the banner is found again each time.
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent('Which Applin was it?')
    expect(banner()).toHaveTextContent(/1 of \d/)
    const next = () => within(banner()).getByRole('button', { name: /^(Next|Finish)$/ })
    expect(next()).toBeDisabled()
    const options = screen.getByRole('dialog', { name: 'Which Applin was it?' })
    fireEvent.click(within(options).getAllByRole('button', { name: /^Applin/ })[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // Back keeps the first answer.
    expect(banner()).toHaveTextContent(/2 of \d/)
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    expect(banner()).toHaveTextContent(/1 of \d/)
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
