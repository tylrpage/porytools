// The line tree's words for a chance step: the opponent's choice reads as their choice, each
// answer as likely, naming the cards they picked.
import { describe, expect, it } from 'vitest'
import cardsJson from '../../public/data/cards.json?raw'
import { CardDb } from '../cards/db.ts'
import type { CardData } from '../cards/types.ts'
import { chanceMore, chanceTitle, ifWords } from './lineTree.ts'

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
