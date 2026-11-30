// A player's own deck and prize lists as they knew them (docs/replay-viewer.md, Knowledge;
// docs/ux-guidelines.md, partly known piles): Top, Bottom, Known in your deck, Not seen yet,
// Known in your prizes. A list with one group takes its heading as its only title.
import type { KnownCard } from '../game/types/KnownCard'
import type { OwnDeck } from '../game/types/OwnDeck'
import type { State } from '../game/solver.ts'
import { group, groupPrints, type ListItem, type ListSection } from './context.ts'

export const ORDER_NOT_KNOWN = 'Order not known'

const items = (contents: [string, number][]): ListItem[] =>
  contents.map(([print, count]) => ({ print, count }))
const size = (contents: [string, number][]) => contents.reduce((n, [, c]) => n + c, 0)

function notSeenYet(own: OwnDeck): ListSection {
  const n = size(own.notSeenYet)
  return {
    label: 'Not seen yet',
    lines: [
      `${n} cards: ${own.notSeenInDeck} in your deck, ${own.notSeenInPrizes} in your prizes`,
      ORDER_NOT_KNOWN,
    ],
    items: items(own.notSeenYet),
  }
}

/** The list's title and sections: one group's heading is the only title. */
export function titled(pile: string, count: number, sections: ListSection[]) {
  if (sections.length === 0) return { title: `${pile} (0)`, sections: [{ items: [] }] }
  if (sections.length > 1) return { title: `${pile} (${count})`, sections }
  const [only] = sections
  // Not seen yet's own line gives its count.
  const n = only.items.reduce((s, i) => s + i.count, 0)
  const title = only.label === 'Not seen yet' ? only.label : `${only.label} (${n})`
  return { title, sections: [{ ...only, label: undefined }] }
}

export function ownDeckList(state: State, player: number, own: OwnDeck) {
  const deck = state.players[player].deck
  const sections: ListSection[] = []
  if (deck.top.length) sections.push({ label: 'Top (top first)', items: group(state, deck.top) })
  if (own.knownInDeck.length)
    sections.push({
      label: 'Known in your deck',
      lines: [ORDER_NOT_KNOWN],
      items: items(own.knownInDeck),
    })
  if (own.notSeenYet.length) sections.push(notSeenYet(own))
  if (deck.bottom.length)
    sections.push({ label: 'Bottom (bottom last)', items: group(state, deck.bottom) })
  return titled('Deck', deck.count + deck.top.length + deck.bottom.length, sections)
}

export function ownPrizeList(own: OwnDeck, prizes: KnownCard[]) {
  const sections: ListSection[] = []
  const known = groupPrints(prizes.flatMap((c) => (c.card ? [c.card] : [])))
  if (known.length)
    sections.push({ label: 'Known in your prizes', lines: [ORDER_NOT_KNOWN], items: known })
  if (own.notSeenYet.length) sections.push(notSeenYet(own))
  return titled('Prizes', prizes.length, sections)
}
