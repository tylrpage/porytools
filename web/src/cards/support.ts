// What the site says about a card's support and review (docs/engine.md, "Status: support and
// review"): unsupported cards are marked on the board, in the log and in results, only where
// `SHOW_SUPPORT` is on (Explore); a draft only says "Not yet reviewed" in its close-up.
// Nothing at all without the support data, which only Explore and the solver load.
import type { CardDb } from './db.ts'
import { SHOW_SUPPORT } from './showSupport.ts'

/** Whether the card with this print is unsupported (treated as blank, in whole or in part). */
export function isUnsupported(db: CardDb, print: string | null): boolean {
  const card = print === null ? undefined : db.cardOfPrint(print)
  const support = card && db.support(card)
  return support !== undefined && 'unsupported' in support
}

/** Whether the card is marked unsupported: it is, and support is shown here. */
export function showsUnsupported(db: CardDb, print: string | null): boolean {
  return SHOW_SUPPORT && isUnsupported(db, print)
}

/** ", unsupported" for a card button's label, or nothing. */
export function unsupportedLabel(db: CardDb, print: string | null): string {
  return showsUnsupported(db, print) ? ', unsupported' : ''
}

/**
 * The close-up's line about the card's support and review: which parts of an unsupported card have no
 * effect (only while support is shown), or "Not yet reviewed" for a draft. Null for a
 * supported, verified card.
 */
export function supportNote(db: CardDb, print: string | null): string | null {
  const card = print === null ? undefined : db.cardOfPrint(print)
  const support = card && db.support(card)
  if (!support) return null
  if ('review' in support) return support.review === 'draft' ? 'Not yet reviewed' : null
  if (!SHOW_SUPPORT) return null
  const parts = support.unsupported
  if (parts.length === 0 && card.kind === 'energy')
    return 'Unsupported: it provides no Energy and has no effect yet.'
  if (parts.length === 0) return 'Unsupported: it has no effect yet.'
  return `Unsupported: ${andList(parts)} ${parts.length === 1 ? 'has' : 'have'} no effect yet.`
}

/** "A", "A and B", "A, B and C". */
function andList(items: string[]): string {
  return items.length <= 1
    ? items.join('')
    : `${items.slice(0, -1).join(', ')} and ${items[items.length - 1]}`
}
