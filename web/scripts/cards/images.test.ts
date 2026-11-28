// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { Card } from '../../src/cards/types.ts'
import { indexTcgdexSets, pickTcgdexImages, tcgdexImageBase } from './images.ts'
import type { TcgdexSet } from './tcgdex.ts'

const set = (id: string, code: string, localIds: string[]): TcgdexSet => ({
  id,
  name: id,
  releaseDate: '2024-01-01',
  serie: { id: 'sv' },
  abbreviation: { official: code },
  cards: localIds.map((localId) => ({ id: `${id}-${localId}`, localId, name: 'x' })),
})

const index = indexTcgdexSets(
  [set('sv06', 'TWM', ['017', '126']), set('svp', 'SVP', ['012']), set('noabbr', '', ['1'])],
  { SVP: 'PR-SV' },
)

const card = (id: string, image?: string): Card =>
  ({
    kind: 'trainer',
    id,
    name: id,
    mark: 'H',
    prints: [id],
    trainer: 'Item',
    tags: [],
    rules: [],
    ...(image ? { image } : {}),
  }) as Card

describe('TCGdex images', () => {
  it('finds a print by set code and number, ignoring zero padding, through aliases', () => {
    expect(tcgdexImageBase(index, 'TWM-17')).toBe('https://assets.tcgdex.net/en/sv/sv06/017')
    expect(tcgdexImageBase(index, 'PR-SV-12')).toBe('https://assets.tcgdex.net/en/sv/svp/012')
    expect(tcgdexImageBase(index, 'TWM-999')).toBeUndefined()
    expect(tcgdexImageBase(index, 'XYZ-1')).toBeUndefined()
  })

  it('uses the best print with a scan, else keeps the source image', async () => {
    const cards = [
      card('TWM-126'),
      card('PR-SV-12', 'https://images.pokemontcg.io/x.png'),
      card('ABC-1'),
    ]
    const missing = new Set(['https://assets.tcgdex.net/en/sv/sv06/126'])
    const stats = await pickTcgdexImages(
      cards,
      { 'TWM-126': ['TWM-126', 'TWM-17'], 'PR-SV-12': ['PR-SV-12'], 'ABC-1': ['ABC-1'] },
      {},
      index,
      async (base) => !missing.has(base) && !base.includes('/svp/'),
    )
    expect(cards.map((c) => c.image)).toEqual([
      'https://assets.tcgdex.net/en/sv/sv06/017/low.webp',
      'https://images.pokemontcg.io/x.png',
      undefined,
    ])
    expect(cards.map((c) => c.imageBackup)).toEqual([undefined, undefined, undefined])
    expect(stats).toEqual({ tcgdex: 1, fallback: 1, none: 1 })
  })

  it("doesn't swap the source image for a scan of a worse print", async () => {
    // Like Basic Energy: TCGdex has no scan of the newest print (ABC-1), whose source image
    // is ABC-1's; an old print (TWM-17) has one but mustn't win. A better print's scan does.
    const cards = [
      card('ABC-1', 'https://images.pokemontcg.io/abc/1.png'),
      card('TWM-126', 'https://images.pokemontcg.io/old.png'),
    ]
    await pickTcgdexImages(
      cards,
      { 'ABC-1': ['ABC-1', 'TWM-17'], 'TWM-126': ['TWM-126', 'TWM-17'] },
      { 'ABC-1': 'ABC-1', 'TWM-126': 'TWM-17' },
      index,
      async () => true,
    )
    expect(cards.map((c) => c.image)).toEqual([
      'https://images.pokemontcg.io/abc/1.png',
      'https://assets.tcgdex.net/en/sv/sv06/126/low.webp',
    ])
  })

  it('keeps the source image as the backup when a scan replaces it', async () => {
    const cards = [card('TWM-126', 'https://images.pokemontcg.io/twm/126.png')]
    await pickTcgdexImages(cards, { 'TWM-126': ['TWM-126'] }, {}, index, async () => true)
    expect(cards[0].image).toBe('https://assets.tcgdex.net/en/sv/sv06/126/low.webp')
    expect(cards[0].imageBackup).toBe('https://images.pokemontcg.io/twm/126.png')
  })

  it('has no backup when the source image is on TCGdex too', async () => {
    const cards = [card('TWM-126', 'https://assets.tcgdex.net/en/sv/sv06/126/low.webp')]
    await pickTcgdexImages(cards, { 'TWM-126': ['TWM-126'] }, {}, index, async () => true)
    expect(cards[0]).not.toHaveProperty('imageBackup')
  })
})
