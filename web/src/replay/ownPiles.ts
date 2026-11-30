// A player's own deck and prize lists as they knew them (docs/replay-viewer.md, Knowledge;
// docs/ux-guidelines.md, partly known piles): Top, Bottom, Known in your deck, Not seen yet
// (before your first deck search), In your deck or prizes (after it, around prizes the record
// never names), Known in your prizes. A list with one group takes its heading as its only
// title. Prizes have no order, so the prize list never mentions one.
import type { KnownCard } from '../game/types/KnownCard'
import type { OwnDeck } from '../game/types/OwnDeck'
import type { State } from '../game/solver.ts'
import { group, groupPrints, type ListItem, type ListSection } from './context.ts'

export const ORDER_NOT_KNOWN = 'Order not known'

const items = (contents: [string, number][]): ListItem[] =>
  contents.map(([print, count]) => ({ print, count }))
const size = (contents: [string, number][]) => contents.reduce((n, [, c]) => n + c, 0)

const NOT_SEEN_YET = 'Not seen yet'
const IN_DECK_OR_PRIZES = 'In your deck or prizes'

const split = (own: OwnDeck, contents: [string, number][]) =>
  `${size(contents)} cards: ${own.splitDeck} in your deck, ${own.splitPrizes} in your prizes`

function notSeenYet(own: OwnDeck, inDeckList: boolean): ListSection {
  return {
    label: NOT_SEEN_YET,
    lines: [split(own, own.notSeenYet), ...(inDeckList ? [ORDER_NOT_KNOWN] : [])],
    items: items(own.notSeenYet),
  }
}

/** The list's title and sections: one group's heading is the only title. */
export function titled(pile: string, count: number, sections: ListSection[]) {
  if (sections.length === 0) return { title: `${pile} (0)`, sections: [{ items: [] }] }
  if (sections.length > 1) return { title: `${pile} (${count})`, sections }
  const [only] = sections
  // Not seen yet's and In your deck or prizes' own line gives their count.
  const n = only.items.reduce((s, i) => s + i.count, 0)
  const counted = only.label !== NOT_SEEN_YET && only.label !== IN_DECK_OR_PRIZES
  const title = counted ? `${only.label} (${n})` : only.label!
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
  if (own.notSeenYet.length) sections.push(notSeenYet(own, true))
  // The record never names some prizes: you saw them, but it can't say which cards they are.
  if (own.inDeckOrPrizes.length)
    sections.push({
      label: IN_DECK_OR_PRIZES,
      lines: [
        split(own, own.inDeckOrPrizes),
        "The log doesn't say which are prizes",
        ORDER_NOT_KNOWN,
      ],
      items: items(own.inDeckOrPrizes),
    })
  if (deck.bottom.length)
    sections.push({ label: 'Bottom (bottom last)', items: group(state, deck.bottom) })
  return titled('Deck', deck.count + deck.top.length + deck.bottom.length, sections)
}

export function ownPrizeList(own: OwnDeck, prizes: KnownCard[]) {
  // Before your first deck search: the cards that could be prizes. From it: your prizes, the
  // ones the record never names face down among them.
  const sections: ListSection[] = own.notSeenYet.length
    ? [notSeenYet(own, false)]
    : prizes.length
      ? [{ label: 'Known in your prizes', items: groupPrints(prizes.map((c) => c.card ?? null)) }]
      : []
  return titled('Prizes', prizes.length, sections)
}
