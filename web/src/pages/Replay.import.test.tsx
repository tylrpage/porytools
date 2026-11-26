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
  it('imports the sample: asks each question, then opens the record', async () => {
    renderReplay()
    const live = await screen.findByRole('region', { name: 'PTCG Live log' })
    fireEvent.click(within(live).getByRole('button', { name: 'Sample' }))
    const value = (label: string) =>
      (within(live).getByLabelText(label) as HTMLTextAreaElement).value
    expect(value('PTCG Live log')).toMatch(/^Setup/)
    expect(value('Your decklist')).toMatch(/Grookey TWM 14/)
    fireEvent.click(within(live).getByRole('button', { name: 'Import' }))

    // A print question: the banner, and the options in a dialog.
    // Each question remounts the viewer, so the banner is found again each time.
    await screen.findByRole('region', { name: 'Import question' })
    const banner = () => screen.getByRole('region', { name: 'Import question' })
    expect(banner()).toHaveTextContent('Which Applin was it?')
    expect(banner()).toHaveTextContent('1 of 2')
    const next = () => within(banner()).getByRole('button', { name: 'Next' })
    expect(next()).toBeDisabled()
    const options = screen.getByRole('dialog', { name: 'Which Applin was it?' })
    fireEvent.click(within(options).getAllByRole('button', { name: /^Applin/ })[0])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument()
    expect(next()).toBeEnabled()
    fireEvent.click(next())

    // The second one; Back keeps the first answer.
    expect(banner()).toHaveTextContent('2 of 2')
    fireEvent.click(within(banner()).getByRole('button', { name: 'Back' }))
    expect(banner()).toHaveTextContent('1 of 2')
    expect(within(banner()).getByRole('button', { name: 'Next' })).toBeEnabled()
    fireEvent.click(within(banner()).getByRole('button', { name: 'Next' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Show options' }))
    const second = screen.getByRole('dialog', { name: 'Which Applin was it?' })
    fireEvent.click(within(second).getAllByRole('button', { name: /^Applin/ })[1])
    fireEvent.click(screen.getByRole('button', { name: 'Confirm' }))
    fireEvent.click(within(banner()).getByRole('button', { name: 'Finish' }))

    // Finished: the normal viewer, with Copy record.
    expect(screen.queryByRole('region', { name: 'Import question' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Copy record' })).toBeInTheDocument()
    fireEvent.keyDown(window, { key: 'End' })
    expect(document.querySelector('.caption')!.textContent).toMatch(/Game over/)
  })
})
