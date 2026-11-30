// The opponent's deck list as the viewer knew it (docs/replay-viewer.md, Knowledge;
// docs/ux-guidelines.md, partly known piles): Top, Bottom, In their deck or hand, Seen this
// game. A list with one group takes its heading as its only title.
import type { OpponentDeck } from '../game/types/OpponentDeck'
import type { State } from '../game/solver.ts'
import { group, type ListItem, type ListSection } from './context.ts'
import { CARDS_NOT_KNOWN, orderLines, titled } from './ownPiles.ts'

const items = (contents: [string, number][]): ListItem[] =>
  contents.map(([print, count]) => ({ print, count }))

export function opponentDeckList(state: State, player: number, theirs: OpponentDeck) {
  const deck = state.players[player].deck
  const count = deck.count + deck.top.length + deck.bottom.length
  const sections: ListSection[] = []
  if (deck.top.length) sections.push({ label: 'Top (top first)', items: group(state, deck.top) })
  if (deck.bottom.length)
    sections.push({ label: 'Bottom (bottom last)', items: group(state, deck.bottom) })
  if (theirs.inDeckOrHand.length)
    sections.push({
      label: 'In their deck or hand',
      lines: orderLines(deck),
      items: items(theirs.inDeckOrHand),
    })
  if (theirs.seenThisGame.length)
    sections.push({ label: 'Seen this game', items: items(theirs.seenThisGame) })
  // Nothing known of the pool: just its count, on the title.
  if (sections.length === 0 && count > 0)
    return { title: `Deck (${count})`, sections: [{ items: [], note: CARDS_NOT_KNOWN }] }
  return titled('Deck', count, sections)
}
