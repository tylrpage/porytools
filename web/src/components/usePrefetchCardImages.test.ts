// Prefetching card images: the TCGdex image only, and the pokemontcg.io backup only when that
// fails (owner, 2026-11-29: never fetch what the user doesn't need).
import { renderHook } from '@testing-library/react'
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { fixtureDb } from '../cards/fixture.ts'
import usePrefetchCardImages from './usePrefetchCardImages.ts'

const loaded: FakeImage[] = []
class FakeImage {
  decoding = ''
  onerror: (() => void) | null = null
  src = ''
  constructor() {
    loaded.push(this)
  }
}

beforeEach(() => {
  loaded.length = 0
  vi.useFakeTimers()
  vi.stubGlobal('Image', FakeImage)
  vi.stubGlobal('matchMedia', () => ({ matches: true }))
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

/** A card with both images (URLs of its own, since each image is prefetched once). */
const withBackup = (n: number) => [
  {
    ...fixtureDb().cards[n],
    image: `https://tcgdex.test/${n}.webp`,
    imageBackup: `https://pokemontcg.test/${n}.png`,
  },
]

it('prefetches only the TCGdex image while it loads', () => {
  const [card] = withBackup(0)
  renderHook(() => usePrefetchCardImages([card]))
  vi.runAllTimers()
  expect(loaded.map((i) => i.src)).toEqual([card.image])
})

it('prefetches the backup image when the TCGdex image fails', () => {
  const [card] = withBackup(1)
  renderHook(() => usePrefetchCardImages([card]))
  vi.runAllTimers()
  loaded[0].onerror?.()
  expect(loaded.map((i) => i.src)).toEqual([card.image, card.imageBackup])
})
