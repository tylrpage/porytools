import { useState } from 'react'
import type { Card } from '../cards/types.ts'

/**
 * The image URL to show for a card: its TCGdex scan, then its backup on pokemontcg.io once
 * that fails to load, then undefined (draw the card without an image). Call `onError` from
 * the img. Mount it per card (keyed), so one card's failures don't carry over to the next.
 */
export default function useCardImage(card: Card | undefined): {
  src: string | undefined
  onError: () => void
} {
  const [failures, setFailures] = useState(0)
  const urls = card ? [card.image, card.imageBackup].filter((u) => u !== undefined) : []
  return { src: urls[failures], onError: () => setFailures((n) => n + 1) }
}
