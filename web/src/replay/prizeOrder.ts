// The order of the prize question's options (docs/live-import.md, The prize question): most
// likely to be among your unknown prizes first, ties in the odds page's card order.
import type { CardDb } from '../cards/db.ts'
import type { Card } from '../cards/types.ts'
import { sortEntries } from '../deck/order.ts'
import type { State } from '../game/solver.ts'

/**
 * Sorts `options` (each print with how many more copies could be prized) by how many copies
 * of it are still unseen: your list's count minus your copies whose identity the game's end
 * state knows (in play, hand, discard, taken or filled-in prizes). With nothing else known,
 * a prize is a given card in proportion to that. A copy shuffled back into the deck counts
 * as unseen again. Ties go by `sortEntries`, so a change to the odds page's order carries
 * over.
 */
export function sortPrizeOptions(
  options: [string, number][],
  decklist: [string, number][],
  end: State | null,
  db: CardDb,
): [string, number][] {
  const listed = new Map<string, number>()
  for (const [print, count] of decklist) listed.set(print, (listed.get(print) ?? 0) + count)
  const known = new Map<string, number>()
  for (const info of Object.values(end?.cards ?? {}))
    if (info.owner === 0 && info.card) known.set(info.card, (known.get(info.card) ?? 0) + 1)
  const unseen = (print: string, upTo: number) =>
    Math.max(upTo, (listed.get(print) ?? 0) - (known.get(print) ?? 0))

  // The deck in the odds page's order, by card (prints with identical text are one card).
  const byCard = new Map<string, { card: Card; count: number }>()
  for (const [print, count] of decklist) {
    const card = db.cardOfPrint(print)
    if (!card) continue
    const entry = byCard.get(card.id) ?? { card, count: 0 }
    entry.count += count
    byCard.set(card.id, entry)
  }
  const rank = new Map(sortEntries([...byCard.values()], db).map((e, i) => [e.card.id, i]))
  const rankOf = (print: string) => rank.get(db.cardOfPrint(print)?.id ?? '') ?? rank.size

  return [...options].sort(
    ([a, na], [b, nb]) => unseen(b, nb) - unseen(a, na) || rankOf(a) - rankOf(b),
  )
}
