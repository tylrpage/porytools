// The line tree's words for a chance step: the opponent's choice reads as their choice, each
// answer as likely, naming the cards they picked.
import { describe, expect, it } from 'vitest'
import cardsJson from '../../public/data/cards.json?raw'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import type { LineOption } from '../game/types/LineOption.ts'
import { chanceTitle, groupWords, ifCaption, ifWords, optionWords } from './lineTree.ts'

const db = new CardDb(JSON.parse(cardsJson) as CardData)

describe("the opponent's choice in the line tree", () => {
  it('is titled as their choice, each answer as likely', () => {
    expect(chanceTitle('opponentsChoice')).toBe("Your opponent's choice (each as likely)")
  })

  it('names the card they choose', () => {
    expect(ifWords(db, 'opponentsChoice', { kind: 'cards', value: ['MEG-76'] }, 0.5)).toBe(
      'If your opponent chooses Riolu (50%)',
    )
  })
})

describe("the first deck search's Prizes chance in the line tree", () => {
  // Its groups are named by the goal cards they leave in the deck (M6a 09).
  it('reads as what the deck still has', () => {
    expect(ifCaption('prizes')).toBe('If your deck still has')
    expect(ifWords(db, 'prizes', { kind: 'cards', value: [] }, 0.979, 'Riolu')).toBe(
      'If your deck still has Riolu (98%)',
    )
  })
})

describe("a draw group's words", () => {
  const riolu = 'ASC-112'
  const solrock = 'ASC-106'
  it('names the cards drawn with their counts, and the searches by what they find', () => {
    expect(groupWords(db, [{ count: 2, prints: [riolu] }])).toBe('2 Riolu')
    expect(
      groupWords(db, [
        { count: 1, prints: [riolu] },
        { count: 2, prints: [solrock, riolu], search: true },
      ]),
    ).toBe('Riolu, 2 searches for Solrock or Riolu')
    expect(groupWords(db, [{ count: 1, prints: [solrock], search: true }])).toBe(
      'A search for Solrock',
    )
  })

  it('counts a class of many alike cards as other cards, a group of none as no outs', () => {
    const alike = ['ASC-181', '30C-127', 'SSP-177']
    expect(groupWords(db, [{ count: 5, prints: alike }])).toBe('5 other cards')
    expect(groupWords(db, [])).toBe('No outs')
    // Entries that differ by one goal card, shown as one: every card named.
    expect(groupWords(db, [{ count: 1, prints: [riolu, solrock, 'ASC-105'], oneOf: true }])).toBe(
      'Riolu or Solrock or Lunatone',
    )
    expect(ifWords(db, 'draw', { kind: 'cards', value: [] }, 0.28, 'No outs')).toBe(
      'If you draw no outs (28%)',
    )
  })

  it('counts the thinning cards that tell apart groups with the same outs', () => {
    expect(groupWords(db, [{ count: 1, prints: [riolu] }], 1)).toBe('Riolu, 1 thinning card')
    expect(groupWords(db, [{ count: 1, prints: [riolu] }], 2)).toBe('Riolu, 2 thinning cards')
    expect(groupWords(db, [{ count: 1, prints: [riolu] }])).toBe('Riolu')
    expect(groupWords(db, [], 1)).toBe('No outs, 1 thinning card')
  })

  it('names a thinnable card the draw kept apart as drawn, after the outs', () => {
    const hariyama = 'MEG-73'
    expect(groupWords(db, [{ count: 1, prints: [hariyama], thinnable: true }])).toBe(
      'No outs, Hariyama drawn',
    )
    expect(
      groupWords(db, [
        { count: 1, prints: [hariyama], thinnable: true },
        { count: 1, prints: [riolu] },
      ]),
    ).toBe('Riolu, Hariyama drawn')
    expect(groupWords(db, [{ count: 1, prints: [hariyama], thinnable: true }], 1)).toBe(
      'No outs, Hariyama drawn, 1 thinning card',
    )
  })
})

describe("an option's words", () => {
  it('says what it plays, an Ability by its name, a search kept for the shuffle', () => {
    const option = (play: LineOption['play'], print: string): LineOption => ({
      play,
      print,
      odds: 0.5,
      steps: 1,
      target: null,
      line: { step: 'end', reached: true },
    })
    expect(optionWords(db, option('keep', '30C-128'))).toBe('Keep Ultra Ball for the shuffle')
    expect(optionWords(db, option('useAbility', 'ASC-105'))).toBe('Use Lunar Cycle')
    expect(optionWords(db, option('keepAbility', 'ASC-105'))).toBe(
      'Use Lunar Cycle after the Supporter',
    )
    expect(optionWords(db, option('bench', 'ASC-105'))).toBe('Bench Lunatone')
    expect(optionWords(db, option('take', '30C-128'))).toBe('Take Ultra Ball')
    expect(optionWords(db, option('takeNothing', ''))).toBe('Take nothing')
    expect(optionWords(db, option('attach', 'SSP-191'))).toBe('Attach Enriching Energy')
    expect(optionWords(db, option('keepAttach', 'SSP-191'))).toBe(
      'Attach Enriching Energy after the Supporter',
    )
    expect(optionWords(db, option('retreat', 'ASC-105'))).toBe('Retreat into Lunatone')
  })
})

describe("an option's target", () => {
  // Options that read alike collapse into the best; when their odds differed, the kept one
  // names which copy it plays onto or from (#69).
  const option = (
    play: LineOption['play'],
    print: string,
    target: LineOption['target'],
  ): LineOption => ({
    play,
    print,
    odds: 1,
    steps: 1,
    target,
    line: { step: 'end', reached: true },
  })
  it('follows the words, with the Pokémon it is onto for an attach or an evolve', () => {
    const lucario = 'MEG-77'
    expect(
      optionWords(db, option('retreat', lucario, { print: lucario, slot: { bench: 2 } })),
    ).toBe('Retreat into Mega Lucario ex (Bench 2)')
    expect(optionWords(db, option('attach', 'SSP-191', { print: 'MEG-76', slot: 'active' }))).toBe(
      'Attach Enriching Energy to Riolu (Active)',
    )
    expect(optionWords(db, option('play', lucario, { print: 'MEG-76', slot: { bench: 1 } }))).toBe(
      'Play Mega Lucario ex onto Riolu (Bench 1)',
    )
    expect(optionWords(db, option('retreat', lucario, null))).toBe('Retreat into Mega Lucario ex')
  })
})
