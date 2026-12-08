// A player's own deck and prize lists as they knew them (docs/replay-viewer.md, Knowledge;
// docs/ux-guidelines.md, partly known piles): Top, Bottom, Known in your deck, Not seen yet
// (before your first deck search), Known in your prizes. A list with one group takes its
// heading as its only title. Prizes have no order, so the prize list never mentions one; a
// deck mentions it only beside a known top or bottom, where it isn't implied.
import type { KnownCard } from '../game/types/KnownCard'
import type { OwnDeck } from '../game/types/OwnDeck'
import type { State } from '../game/solver.ts'
import { group, groupPrints, plural, type ListItem, type ListSection } from './context.ts'

export const ORDER_NOT_KNOWN = 'Order not known'
/** A deck none of whose cards are known. */
export const CARDS_NOT_KNOWN = 'Cards not known'

/** "Order not known" for a deck's unordered groups, only when part of its order is known. */
export const orderLines = (deck: { top: unknown[]; bottom: unknown[] }) =>
  deck.top.length || deck.bottom.length ? [ORDER_NOT_KNOWN] : []

/** A deck's known bottom cards. A group shuffled onto the bottom (Special Red Card's hand) has
 * no order, so the heading drops "bottom last" for "Order not known". */
export function bottomSection(
  state: State,
  deck: { bottom: number[]; bottomGroups: number[] },
): ListSection {
  const ordered = deck.bottomGroups.every((n) => n === 1)
  return {
    label: ordered ? 'Bottom (bottom last)' : 'Bottom',
    lines: ordered ? undefined : [ORDER_NOT_KNOWN],
    items: group(state, deck.bottom),
  }
}

/** The bottom card when it's known which one it is (not inside a group with no order). */
export const knownBottom = (deck: { bottom: number[]; bottomGroups: number[] }) =>
  deck.bottomGroups.at(-1) === 1 ? deck.bottom.at(-1) : undefined

const items = (contents: [string, number][]): ListItem[] =>
  contents.map(([print, count]) => ({ print, count }))
const size = (contents: [string, number][]) => contents.reduce((n, [, c]) => n + c, 0)

const NOT_SEEN_YET = 'Not seen yet'

const split = (own: OwnDeck, contents: [string, number][]) =>
  `${size(contents)} cards: ${own.splitDeck} in your deck, ${own.splitPrizes} in your prizes`

function notSeenYet(own: OwnDeck, order: string[]): ListSection {
  return {
    label: NOT_SEEN_YET,
    lines: [split(own, own.notSeenYet), ...order],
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
  const title = only.label === NOT_SEEN_YET ? only.label : `${only.label} (${n})`
  return { title, sections: [{ ...only, label: undefined }] }
}

export function ownDeckList(state: State, player: number, own: OwnDeck) {
  const deck = state.players[player].deck
  const order = orderLines(deck)
  const sections: ListSection[] = []
  if (deck.top.length) sections.push({ label: 'Top (top first)', items: group(state, deck.top) })
  if (own.knownInDeck.length)
    sections.push({
      label: 'Known in your deck',
      // Prizes the record never names count as in the deck: you saw them, it can't say
      // which they are.
      lines: [
        ...(own.unnamedPrizes
          ? [`Includes ${plural(own.unnamedPrizes, 'prize')} the log doesn't name`]
          : []),
        ...order,
      ],
      items: items(own.knownInDeck),
    })
  if (own.notSeenYet.length) sections.push(notSeenYet(own, order))
  if (deck.bottom.length) sections.push(bottomSection(state, deck))
  return titled('Deck', deck.count + deck.top.length + deck.bottom.length, sections)
}

export function ownPrizeList(own: OwnDeck, prizes: KnownCard[]) {
  // Before your first deck search: the cards that could be prizes. From it: your prizes, the
  // ones the record never names face down among them.
  const sections: ListSection[] = own.notSeenYet.length
    ? [notSeenYet(own, [])]
    : prizes.length
      ? [{ label: 'Known in your prizes', items: groupPrints(prizes.map((c) => c.card ?? null)) }]
      : []
  return titled('Prizes', prizes.length, sections)
}
