// The table, laid out like the playmat in porytools' own look: prizes left, deck and discard
// right, the Active Spot in the centre with the Bench behind it, the Stadium on the middle
// line. The top player is mirrored top to bottom only (Active nearest the middle line), so
// both players' prizes are on the left. See docs/replay-viewer.md.
import { useEffect, useRef, type CSSProperties, type ReactNode } from 'react'
import type { Pokemon } from '../game/types/Pokemon'
import { unsupportedLabel } from '../cards/support.ts'
import CardFace from './CardFace.tsx'
import {
  conditionLabels,
  confirmFor,
  energyKind,
  group,
  groupPrints,
  isTool,
  itemsText,
  optionIn,
  plural,
  pokemonLabel,
  touched,
  useViewer,
  type ListSection,
} from './context.ts'
import { opponentDeckList } from './opponentPiles.ts'
import {
  bottomSection,
  CARDS_NOT_KNOWN,
  knownBottom,
  orderLines,
  ownDeckList,
  ownPrizeList,
} from './ownPiles.ts'
import { cardName } from './steps.ts'
import UnsupportedMark from './UnsupportedMark.tsx'

const vars = (v: Record<string, number>) => v as CSSProperties

const cls = (...names: (string | false | undefined)[]) => names.filter(Boolean).join(' ')

export default function Board({
  bottom,
  onlyNamed = null,
  caption,
}: {
  bottom: number
  /** A player whose cards are all unknown (the passive opponent at node 0): their area shows
   *  only their name. */
  onlyNamed?: number | null
  caption: ReactNode
}) {
  const { state } = useViewer()
  const top = 1 - bottom
  // Cards are only pending inside an action; if a record leaves some there, show them.
  const pending = [...state.players[top].pending, ...state.players[bottom].pending]
  return (
    <div className="board-box">
      <div className="board">
        <PlayerArea player={top} at="top" onlyName={onlyNamed === top} />
        <div className="mid">
          <Stadium />
          <div className="caption" aria-live="polite">
            {caption}
          </div>
          {pending.length > 0 && <Pending ids={pending} />}
        </div>
        <PlayerArea player={bottom} at="bottom" onlyName={onlyNamed === bottom} />
      </div>
    </div>
  )
}

function PlayerArea({
  player,
  at,
  onlyName,
}: {
  player: number
  at: 'top' | 'bottom'
  onlyName: boolean
}) {
  const v = useViewer()
  const p = v.state.players[player]
  const content = (
    <>
      {at === 'top' && <HandStrip player={player} />}
      <div className="mat">
        <Prizes player={player} />
        <div className="active-row">
          {p.active ? (
            <PokemonCard mon={p.active} where="Active" />
          ) : (
            <span className="slot">
              <span className="visually-hidden">Active Spot: empty</span>
            </span>
          )}
        </div>
        <div className="bench-row">
          {p.bench.map((mon) => (
            <PokemonCard key={mon.stack[0]} mon={mon} where="Bench" />
          ))}
        </div>
        <div className="deck-cell">
          <Deck player={player} />
        </div>
        <div className="discard-cell">
          {p.lostZone.length > 0 && <Discard player={player} lost />}
          <Discard player={player} />
        </div>
      </div>
      {at === 'bottom' && <Hand player={player} />}
    </>
  )
  return (
    <section className={`area ${at} side-${v.side(player)}`} aria-label={v.name(player)}>
      <PlayerName player={player} />
      {/* Laid out but not shown, so the area keeps its size (the board never shifts). */}
      {onlyName ? (
        <div className="area-unknown" aria-hidden="true" inert>
          {content}
        </div>
      ) : (
        content
      )}
    </section>
  )
}

function PokemonCard({ mon, where }: { mon: Pokemon; where: string }) {
  const v = useViewer()
  const { db, state } = v
  const top = mon.stack[mon.stack.length - 1]
  const print = state.cards[top]?.card ?? null
  const under = mon.stack.slice(0, -1)
  const tools = mon.attached.filter((id) => isTool(db, state.cards[id]?.card))
  const energy = mon.attached.filter((id) => !tools.includes(id))
  const conditions = conditionLabels(mon)
  const abilityUsed = v.abilityUsed.has(mon.stack[0])
  const sections: ListSection[] = []
  if (under.length) sections.push({ label: 'Evolved from', items: group(state, under) })
  if (mon.attached.length) sections.push({ label: 'Attached', items: group(state, mon.attached) })
  const option = optionIn(v, mon.stack)
  return (
    <button
      type="button"
      className={cls(
        'mon',
        (option !== undefined || touched(v, [...mon.stack, ...mon.attached])) && 'hit',
      )}
      data-rot={mon.conditions.rotation ?? undefined}
      aria-label={`${pokemonLabel(v, mon, where)}${optionLabel(v, option)}`}
      onClick={() =>
        v.show({
          kind: 'closeUp',
          print: mon.faceDown ? null : print,
          sections,
          confirm: option === undefined ? undefined : confirmFor(v, option),
        })
      }
    >
      <span className="mon-card">
        {under.map((id, i) => (
          <span key={id} className="mon-under" style={vars({ '--i': under.length - i })} />
        ))}
        {tools.map((id, i) => (
          <span key={id} className="mon-tool" style={vars({ '--i': i })}>
            <CardFace db={db} print={state.cards[id]?.card ?? null} />
            <UnsupportedMark db={db} print={state.cards[id]?.card ?? null} />
          </span>
        ))}
        <CardFace db={db} print={print} back={mon.faceDown} />
        {!mon.faceDown && <UnsupportedMark db={db} print={print} />}
        {mon.counters > 0 && <span className="mon-damage">{mon.counters * 10}</span>}
        {energy.length > 0 && (
          <span className="mon-energy">
            {energy.map((id) => (
              <span key={id} className="energy" data-type={energyKind(db, state.cards[id]?.card)} />
            ))}
          </span>
        )}
      </span>
      {option !== undefined && <PickTag picked={v.pick?.picked === option} />}
      {(conditions.length > 0 || abilityUsed) && (
        <span className="mon-conds">
          {conditions.map((c) => (
            <span key={c} className="cond">
              {c}
            </span>
          ))}
          {abilityUsed && <span className="cond ability-used">Ability used</span>}
        </span>
      )}
    </button>
  )
}

/** Marks a question's option on the board; the outline alone would be colour only. */
function PickTag({ picked }: { picked: boolean }) {
  return (
    <span className={cls('pick-tag', picked && 'picked')} aria-hidden="true">
      {picked ? 'Picked' : 'Pick'}
    </span>
  )
}

function optionLabel(v: ReturnType<typeof useViewer>, option: number | undefined): string {
  if (option === undefined) return ''
  return v.pick?.picked === option ? ', your pick' : ', an option to pick'
}

function Prizes({ player }: { player: number }) {
  const v = useViewer()
  const { db, state } = v
  const prizes = state.players[player].prizes
  // Face up only where the viewpoint's player knew them (docs/replay-viewer.md, Knowledge).
  const known = v.knowledge?.players[player].prizes
  const own = v.knowledge?.players[player].ownDeck
  const printOf = (id: number) =>
    known ? (known.find((c) => c.id === id)?.card ?? null) : (state.cards[id]?.card ?? null)
  const items = groupPrints(prizes.map(printOf))
  const hit = touched(v, prizes)
  // The highlight goes on each changed card, not the whole column, like every other card.
  return (
    <button
      type="button"
      className="prizes"
      aria-label={`Prizes: ${plural(prizes.length, 'card')}${hit ? `, ${v.hitText}` : ''}`}
      onClick={() =>
        v.show({
          kind: 'list',
          ...(own && known
            ? ownPrizeList(own, known)
            : {
                title: `Prizes (${prizes.length})`,
                // Prizes have no order that matters, so the list doesn't mention one.
                sections: [{ items }],
              }),
        })
      }
    >
      <span className="fan" style={vars({ '--n': prizes.length })}>
        {/* Empty: the slot is placed exactly as the first prize would be. */}
        {prizes.length === 0 && (
          <span className="fan-card" style={vars({ '--i': 0 })}>
            <span className="slot" />
          </span>
        )}
        {/* Reversed: the next prize taken (the first) is lowest, drawn on top of the rest. */}
        {[...prizes].reverse().map((id, i) => (
          <span
            key={id}
            className={cls('fan-card', touched(v, [id]) && 'hit')}
            style={vars({ '--i': i })}
          >
            <CardFace db={db} print={printOf(id)} />
          </span>
        ))}
      </span>
      <span className="count">{prizes.length}</span>
    </button>
  )
}

function Deck({ player }: { player: number }) {
  const v = useViewer()
  const { db, state } = v
  const own = v.knowledge?.players[player].ownDeck
  const theirs = v.knowledge?.players[player].opponentDeck
  const deck = state.players[player].deck
  const count = deck.count + deck.top.length + deck.bottom.length
  const topPrint = deck.top.length ? (state.cards[deck.top[0]]?.card ?? null) : null
  const bottomId = knownBottom(deck)
  const bottomPrint = bottomId === undefined ? null : (state.cards[bottomId]?.card ?? null)
  const sections: ListSection[] = []
  if (deck.top.length) sections.push({ label: 'Top (top first)', items: group(state, deck.top) })
  sections.push(
    // With knowledge, the pool's contents come only from it: a Live import's state knows
    // your filled-in prizes, so its contents would give them away.
    deck.contents && !v.knowledge
      ? {
          label: deck.top.length || deck.bottom.length ? 'In between' : undefined,
          lines: orderLines(deck),
          items: deck.contents.map(([print, n]) => ({ print, count: n })),
        }
      : {
          lines: deck.count ? orderLines(deck) : undefined,
          items: [],
          note: deck.count ? CARDS_NOT_KNOWN : undefined,
        },
  )
  if (deck.bottom.length) sections.push(bottomSection(state, deck))
  const hit = v.focus?.decks.has(player) || touched(v, [...deck.top, ...deck.bottom])
  const known = [
    topPrint && `top: ${cardName(db, topPrint)}`,
    bottomPrint && `bottom: ${cardName(db, bottomPrint)}`,
  ]
    .filter(Boolean)
    .join(', ')
  return (
    <button
      type="button"
      className={cls('pile', hit && 'hit')}
      aria-label={`Deck: ${plural(count, 'card')}${known ? `, ${known}` : ''}${hit ? `, ${v.hitText}` : ''}`}
      onClick={() =>
        v.show({
          kind: 'list',
          ...(own
            ? ownDeckList(state, player, own)
            : theirs
              ? opponentDeckList(state, player, theirs)
              : { title: `Deck (${count})`, sections }),
        })
      }
    >
      {count === 0 ? (
        <span className="slot" />
      ) : (
        <>
          {bottomPrint && !topPrint && (
            <span className="pile-under">
              <CardFace db={db} print={bottomPrint} />
            </span>
          )}
          <CardFace db={db} print={topPrint} />
        </>
      )}
      <span className="count">{count}</span>
    </button>
  )
}

function Discard({ player, lost = false }: { player: number; lost?: boolean }) {
  const v = useViewer()
  const { db, state } = v
  const p = state.players[player]
  const ids = lost ? p.lostZone : p.discard
  const name = lost ? 'Lost Zone' : 'Discard pile'
  const topPrint = ids.length ? (state.cards[ids[ids.length - 1]]?.card ?? null) : null
  const hit = touched(v, ids)
  const newestFirst = [...ids].reverse()
  return (
    <button
      type="button"
      className={cls('pile', lost && 'lost', hit && 'hit')}
      aria-label={`${name}: ${plural(ids.length, 'card')}${topPrint ? `, top: ${cardName(db, topPrint)}` : ''}${hit ? `, ${v.hitText}` : ''}`}
      onClick={() =>
        v.show({
          kind: 'list',
          title: `${name} (${ids.length})`,
          sections: [
            {
              label: ids.length ? 'Newest first' : undefined,
              items: group(state, newestFirst),
              note: ids.length ? undefined : 'Empty',
            },
          ],
        })
      }
    >
      {ids.length === 0 ? <span className="slot" /> : <CardFace db={db} print={topPrint} />}
      <span className="count">{ids.length}</span>
      {lost && <span className="pile-name">Lost Zone</span>}
    </button>
  )
}

/** A vertical wheel over a row that scrolls sideways scrolls the row, and never the page,
 *  even at either end (owner, 2026-11-30). Needs a non-passive listener to stop the page
 *  scrolling, which React's onWheel can't do. */
function useWheelScrollsSideways<T extends HTMLElement>() {
  const ref = useRef<T>(null)
  useEffect(() => {
    const el = ref.current
    if (!el) return
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return
      const max = el.scrollWidth - el.clientWidth
      if (max <= 0) return
      const unit = e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? el.clientWidth : 1
      e.preventDefault()
      el.scrollLeft += e.deltaY * unit
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    return () => el.removeEventListener('wheel', onWheel)
  }, [])
  return ref
}

/** The bottom player's hand: full-size cards in a row that scrolls sideways. No label or
 *  count, so the cards get the height (owner, round 7); each card opens its close-up. */
function Hand({ player }: { player: number }) {
  const v = useViewer()
  const { db, state } = v
  const hand = state.players[player].hand
  const scroller = useWheelScrollsSideways<HTMLUListElement>()
  return (
    <div className="hand-row">
      <ul className="hand" aria-label="Hand" ref={scroller}>
        {hand.map((id) => {
          const print = state.cards[id]?.card ?? null
          const hit = touched(v, [id])
          const option = optionIn(v, [id])
          return (
            <li key={id}>
              <button
                type="button"
                className={cls('hand-card', (hit || option !== undefined) && 'hit')}
                aria-label={`${cardName(db, print)}${unsupportedLabel(db, print)}${hit ? `, ${v.hitText}` : ''}${optionLabel(v, option)}`}
                onClick={() =>
                  v.show({
                    kind: 'closeUp',
                    print,
                    confirm: option === undefined ? undefined : confirmFor(v, option),
                  })
                }
              >
                <CardFace db={db} print={print} />
                <UnsupportedMark db={db} print={print} />
                {option !== undefined && <PickTag picked={v.pick?.picked === option} />}
              </button>
            </li>
          )
        })}
      </ul>
    </div>
  )
}

/** In the area's outer corner, over the board: it takes no height. Hidden from screen
 *  readers, which already get the name as the area's label. */
function PlayerName({ player }: { player: number }) {
  const v = useViewer()
  return (
    <span className={`player player-${v.side(player)} area-name`} aria-hidden="true">
      {v.name(player)}
    </span>
  )
}

/** The top player's hand: a thin strip of small cards (backs unless known); tapping it lists
 *  them with the count. */
function HandStrip({ player }: { player: number }) {
  const v = useViewer()
  const { db, state } = v
  const hand = state.players[player].hand
  const items = group(state, hand)
  // Changed cards are highlighted one by one; the strip itself gets no outline.
  const hit = touched(v, hand)
  return (
    <button
      type="button"
      className="hand-strip"
      aria-label={`Hand: ${plural(hand.length, 'card')}${hand.length ? ` (${itemsText(db, items)})` : ''}${hit ? `, ${v.hitText}` : ''}`}
      onClick={() =>
        v.show({ kind: 'list', title: `Hand (${hand.length})`, sections: [{ items }] })
      }
    >
      <span className="strip-cards">
        {hand.map((id) => (
          <span key={id} className={cls('strip-card', touched(v, [id]) && 'hit')}>
            <CardFace db={db} print={state.cards[id]?.card ?? null} />
          </span>
        ))}
      </span>
    </button>
  )
}

/** Two cards wide: a Legendary Stadium is two cards side by side. */
function Stadium() {
  const v = useViewer()
  const { db, state } = v
  const ids = state.stadium
  return (
    <div className="stadium">
      {ids.map((id) => {
        const print = state.cards[id]?.card ?? null
        const hit = touched(v, [id])
        return (
          <button
            key={id}
            type="button"
            className={cls('stadium-card', hit && 'hit')}
            aria-label={`Stadium: ${cardName(db, print)}${unsupportedLabel(db, print)}${hit ? `, ${v.hitText}` : ''}`}
            onClick={() => v.show({ kind: 'closeUp', print })}
          >
            <CardFace db={db} print={print} />
            <UnsupportedMark db={db} print={print} />
          </button>
        )
      })}
      {ids.length === 0 && <span className="slot stadium-empty">No Stadium</span>}
    </div>
  )
}

function Pending({ ids }: { ids: number[] }) {
  const v = useViewer()
  const { db, state } = v
  return (
    <div className="pending">
      <span className="pending-label">Being played</span>
      {ids.map((id) => {
        const print = state.cards[id]?.card ?? null
        return (
          <button
            key={id}
            type="button"
            className="pending-card"
            aria-label={cardName(db, print)}
            onClick={() => v.show({ kind: 'closeUp', print })}
          >
            <CardFace db={db} print={print} />
          </button>
        )
      })}
    </div>
  )
}
