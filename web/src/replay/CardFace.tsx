import useCardImage from '../components/useCardImage.ts'
import type { CardDb } from '../cards/db.ts'
import { printLabel } from '../cards/ids.ts'

/**
 * A card on the board: its small image from the card data's CDN (never hosted here), a drawn
 * face when there's no image, or our own card back for cards the viewer doesn't know. The
 * size comes from the parent; labels go on the button around it, so the image has no alt.
 */
export default function CardFace(props: {
  db: CardDb
  print: string | null
  back?: boolean
  alt?: string
}) {
  // Keyed by print, so failed images don't stick to the next card shown here.
  return <Face key={props.print ?? ''} {...props} />
}

function Face({
  db,
  print,
  back = false,
  alt = '',
}: {
  db: CardDb
  print: string | null
  back?: boolean
  alt?: string
}) {
  const card = print === null ? undefined : db.cardOfPrint(print)
  const image = useCardImage(card)
  if (back || print === null) return <span className="rc rc-back" />
  if (image.src) {
    return (
      <img
        // Keyed by URL, so the backup gets a fresh img rather than the failed one's state.
        key={image.src}
        className="rc"
        src={image.src}
        alt={alt}
        decoding="async"
        draggable={false}
        onError={image.onError}
      />
    )
  }
  return (
    <span className="rc rc-blank">
      <span className="rc-name">{card?.name ?? printLabel(print)}</span>
      {card?.kind === 'pokemon' && (
        <span className="rc-info">
          {card.hp} HP · {card.types.join(' / ')}
        </span>
      )}
      {card?.kind === 'trainer' && <span className="rc-info">{card.trainer}</span>}
      {card?.kind === 'energy' && <span className="rc-info">Energy</span>}
    </span>
  )
}
