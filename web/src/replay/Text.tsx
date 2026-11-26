import CardName from '../components/CardName.tsx'
import type { CardRef, Part } from '../game/replay.ts'
import type { Flag } from '../game/types/Flag'
import { useViewer } from './context.ts'

/** A description, with card names in their owner's colour and the card on hover. */
export function Text({ parts }: { parts: Part[] }) {
  return <>{parts.map((p, i) => (typeof p === 'string' ? p : <Ref key={i} card={p} />))}</>
}

function Ref({ card }: { card: CardRef }) {
  const { db, side } = useViewer()
  if (card.print === null) return <span className="muted">unknown card</span>
  const data = db.cardOfPrint(card.print)
  const cls = card.owner === undefined ? undefined : `player-${side(card.owner)}`
  return <span className={cls}>{data ? <CardName card={data} /> : db.printLabel(card.print)}</span>
}

/** A player's name in their colour. */
export function Player({ player }: { player: number }) {
  const { side, name } = useViewer()
  return <span className={`player player-${side(player)}`}>{name(player)}</span>
}

/** The `inferred` tag, explained on hover or tap. */
export function FlagTag({ flag }: { flag?: Flag }) {
  if (!flag) return null
  const help = 'Not in the source: worked out from the rules or the card.'
  return (
    <span className="col-help flag-tag">
      <button
        type="button"
        aria-label={`${flag}: ${help}`}
        onKeyDown={(e) => {
          if (e.key === 'Escape') e.currentTarget.blur()
        }}
      >
        {flag}
      </button>
      <span role="tooltip">{help}</span>
    </span>
  )
}
