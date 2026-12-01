// What the site says about a card's support and review (docs/engine.md, "Status: support and
// review"): unsupported cards are marked on the board, in the log and in results, and a draft
// says "Not yet reviewed" in its close-up. All of it comes from the support data, which the
// replay viewer loads only for analysis and hands to the board only while the Analysis tab or
// sheet is open (owner, 2026-11-29/30): with the plain card data these say nothing.
import type { CardDb } from './db.ts'

/** Whether the card with this print is unsupported (treated as blank, in whole or in part). */
export function isUnsupported(db: CardDb, print: string | null): boolean {
  const card = print === null ? undefined : db.cardOfPrint(print)
  const support = card && db.support(card)
  return support !== undefined && 'unsupported' in support
}

/** ", unsupported" for a card button's label, or nothing. */
export function unsupportedLabel(db: CardDb, print: string | null): string {
  return isUnsupported(db, print) ? ', unsupported' : ''
}

/**
 * The close-up's line about the card's support and review: which parts of an unsupported card
 * have no effect, or "Not yet reviewed" for a draft. Null for a supported, verified card, or
 * without the support data.
 */
export function supportNote(db: CardDb, print: string | null): string | null {
  const card = print === null ? undefined : db.cardOfPrint(print)
  const support = card && db.support(card)
  if (!support) return null
  if ('review' in support) return support.review === 'draft' ? 'Not yet reviewed' : null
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
