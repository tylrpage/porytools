// The line tree's words for a chance step: the opponent's choice reads as their choice, each
// answer as likely, naming the cards they picked.
import { describe, expect, it } from 'vitest'
import cardsJson from '../../public/data/cards.json?raw'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { chanceMore, chanceTitle, chanceWords, ifWords } from './lineTree.ts'

const db = new CardDb(JSON.parse(cardsJson) as CardData)

describe("the opponent's choice in the line tree", () => {
  it('is titled as their choice, each answer as likely', () => {
    expect(chanceTitle('opponentsChoice')).toBe("Your opponent's choice (each as likely)")
    expect(chanceMore('opponentsChoice', 2)).toBe('2 more choices')
  })

  it('names the card they choose', () => {
    expect(ifWords(db, 'opponentsChoice', { kind: 'cards', value: ['MEG-76'] }, 0.5)).toBe(
      'If your opponent chooses Riolu (50%)',
    )
  })
})

describe("an estimate's sampled step in the line tree", () => {
  it('says how many outcomes it was worked out from, and each one how many of those it was', () => {
    expect(chanceTitle('draw', 400)).toBe('Draw · 400 picked by their chance')
    expect(chanceWords(34 / 400, 400)).toBe('34 of 400')
    expect(chanceWords(0.34)).toBe('34%')
    expect(ifWords(db, 'draw', { kind: 'cards', value: ['MEG-76'] }, 34 / 400, 400)).toBe(
      'If you draw Riolu (34 of 400)',
    )
  })
})
