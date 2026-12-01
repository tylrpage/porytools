// Setup goals from node 0 (M6 15) against the odds page: for real tournament decklists
// (internal test set; nothing from it is published) with every card blanked (renamed, so no
// card file finds it), so no card draws or searches, the solver's odds by your turn 1 and 2, going first
// and second, mulligans included, are the odds page's exact numbers (`chance` in odds.ts,
// which shares no code with the solver).
import { beforeAll, describe, expect, it } from 'vitest'
import { CardDb } from '../cards/db.ts'
import type { Card, CardData } from '../cards/types.ts'
import { parseDecklist, type DeckEntry } from '../deck/parse.ts'
import { chance, isBasicPokemon } from '../odds/odds.ts'
import { cardDataFor, loadSolver } from './solver.ts'
import type { GoalOdds } from './types/GoalOdds'
import * as wasm from './wasm/porytools_solver.js'
import wasmDataUrl from './wasm/porytools_solver_bg.wasm?inline'
import cardsJson from '../../public/data/cards.json?raw'
import testDecklists from '../../../data/test-decklists.json?raw'

beforeAll(async () => {
  const bytes = Uint8Array.from(atob(wasmDataUrl.slice(wasmDataUrl.indexOf(',') + 1)), (c) =>
    c.charCodeAt(0),
  )
  await loadSolver(bytes)
})

const db = new CardDb(JSON.parse(cardsJson) as CardData)
const lists = Object.values(
  (JSON.parse(testDecklists) as { lists: Record<string, string[]> }).lists,
)

/** A card renamed, so no card file finds it and the solver plays it blank. */
const blank = (card: Card): Card => ({
  ...card,
  id: `BLANK-${card.id}`,
  prints: card.prints.map((p) => `BLANK-${p}`),
})

/** A decklist with its cards blanked, as the WASM takes it: card data and `[print, count]`. */
function blanked(entries: DeckEntry[]) {
  const decklist = entries.map((e) => [e.card.id, e.count] as [string, number])
  const cards = cardDataFor(db, decklist, '').map(blank)
  const ids = new Map(cardDataFor(db, decklist, '').map((c, i) => [c.id, cards[i].id]))
  return {
    cards: JSON.stringify(cards),
    decklist: JSON.stringify(decklist.map(([id, n]) => [ids.get(id)!, n])),
  }
}

function solve(
  entries: DeckEntry[],
  goal: Card,
  atLeast: number,
  turn: 1 | 2,
  going: 'first' | 'second',
) {
  const { cards, decklist } = blanked(entries)
  const record = wasm.new_game(cards, decklist)
  const inHand = { part: 'inHand', cards: { names: [goal.name] }, atLeast }
  const horizon = turn === 1 ? 'yourTurn1' : 'yourTurn2'
  const answer = JSON.parse(
    wasm.odds(record, undefined, JSON.stringify(inHand), horizon, cards, going),
  ) as GoalOdds
  if (answer.kind !== 'odds') throw new Error('no odds')
  return answer.odds
}

describe('setup goals from node 0 match the odds page', () => {
  // Three real lists; the goal is each list's most-played card that isn't a Basic Pokémon
  // (a Basic may have to start as the Active, which the odds page doesn't model).
  for (const [i, list] of lists.slice(0, 3).entries()) {
    const entries = parseDecklist(list.join('\n'), db).lines
    const goal = entries
      .filter((e) => !isBasicPokemon(e.card))
      .reduce((a, b) => (b.count > a.count ? b : a))
    for (const atLeast of [1, 2])
      it(`list ${i + 1}: at least ${atLeast} ${goal.card.kind}`, () => {
        const group = new Set(
          entries.filter((e) => e.card.name === goal.card.name).map((e) => e.card.id),
        )
        for (const turn of [1, 2] as const) {
          const expected = chance(entries, [{ group, atLeast }], turn).p
          for (const going of ['first', 'second'] as const) {
            const odds = solve(entries, goal.card, atLeast, turn, going)
            expect(odds, `turn ${turn}, going ${going}`).toBeCloseTo(expected, 9)
          }
        }
      })
  }
})
