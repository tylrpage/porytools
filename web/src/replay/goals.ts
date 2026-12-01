// Goals as the builder makes them (docs/replay-viewer.md, The goal builder): the condition
// rows become the solver's `Goal` and the goal in words.
import type { CardDb } from '../cards/db.ts'
import { cardOptions } from '../components/cardOptions.ts'
import { resolveConditions, type Conditions, type Resolved } from '../components/conditions.ts'
import { builtInGroups, copiesIn } from '../odds/groups.ts'
import type { GoalPart } from './study.ts'
import type { DeckEntry } from '../deck/parse.ts'
import { sortEntries } from '../deck/order.ts'
import type { GameRecord, State } from '../game/solver.ts'
import type { Goal } from '../game/types/Goal'

/** The In hand goal for the rows: every print of each card in a row's card or group. */
export function goalOf(db: CardDb, parts: Resolved[][]): Goal {
  const inHand = (c: Resolved): Goal => ({
    part: 'inHand',
    cards: { names: [], prints: [...c.option.ids].flatMap((id) => db.card(id)?.prints ?? [id]) },
    atLeast: c.atLeast,
  })
  const any = (part: Resolved[]): Goal =>
    part.length === 1 ? inHand(part[0]) : { part: 'or', parts: part.map(inHand) }
  return parts.length === 1 ? any(parts[0]) : { part: 'and', parts: parts.map(any) }
}

/** "At least 1 Rare Candy in hand", "(At least 1 A or at least 2 B) and at least 1 C in hand". */
export function goalWords(parts: Resolved[][]): string {
  const text = parts
    .map((part) => {
      const any = part.map((c) => `at least ${c.atLeast} ${c.option.label}`).join(' or ')
      return part.length > 1 && parts.length > 1 ? `(${any})` : any
    })
    .join(' and ')
  return `${text.replace(/[a-z]/, (ch) => ch.toUpperCase())} in hand`
}

/** The cards a player's goals can name: their decklist, or else the cards of theirs the
 *  record shows. In the site's card order. */
export function playerEntries(
  db: CardDb,
  record: GameRecord,
  state: State,
  player: number,
): DeckEntry[] {
  const counts = new Map<string, DeckEntry>()
  const add = (print: string, count: number) => {
    const card = db.cardOfPrint(print)
    if (!card) return
    const entry = counts.get(card.id) ?? { card, count: 0 }
    entry.count += count
    counts.set(card.id, entry)
  }
  const decklist = record.players[player].decklist
  if (decklist) for (const [print, count] of decklist) add(print, count)
  else
    for (const info of Object.values(state.cards))
      if (info.owner === player && info.card) add(info.card, 1)
  return sortEntries([...counts.values()], db)
}

/** The rows the builder made, as the Study keeps them. */
export function storedRows(parts: Resolved[][]): GoalPart[][] {
  return parts.map((part) =>
    part.map((c) => ({ part: 'inHand', key: c.option.key, atLeast: c.atLeast })),
  )
}

/** A stored goal's rows as the builder's own rows (what Edit reopens). */
export function builderRows(rows: GoalPart[][]): Conditions {
  return rows.map((row) => row.map((p) => ({ key: p.key, atLeast: p.atLeast })))
}

/** A stored goal's rows against the cards a player can name at its node. */
export function resolveStored(entries: DeckEntry[], rows: GoalPart[][]): Resolved[][] {
  const options = cardOptions(entries, builtInGroups(entries))
  return resolveConditions(builderRows(rows), options, (ids) => copiesIn(entries, ids))
}

/** A stored goal in words without the node's cards (for links to goals elsewhere): cards
 *  by name, so two prints of one name read alike. */
export function storedWords(db: CardDb, rows: GoalPart[][]): string {
  return goalWords(
    rows.map((row) =>
      row.map((p) => {
        const id = p.key.replace(/^card:/, '')
        return {
          option: { key: p.key, label: db.card(id)?.name ?? id, ids: new Set([id]) },
          atLeast: p.atLeast,
        }
      }),
    ),
  )
}
