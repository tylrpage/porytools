import { useEffect } from 'react'
import type { Card } from '../cards/types.ts'

const prefetched = new Set<string>()

/** Prefetch one image, once per page load; `fallback` runs if it fails to load. */
function prefetch(url: string, fallback?: () => void) {
  if (prefetched.has(url)) return
  prefetched.add(url)
  const img = new Image()
  img.decoding = 'async'
  if (fallback) img.onerror = fallback
  img.src = url
}

/**
 * Warm the browser cache with these cards' images, so hovering shows them at once. Mouse
 * devices only (phones would download images that may never be looked at), when idle. The
 * backup image (`imageBackup`, what `useCardImage` shows when TCGdex fails) only after the
 * TCGdex one fails, so nobody downloads an image they don't need.
 */
export default function usePrefetchCardImages(cards: readonly Card[]) {
  // Each image with its backup, as one string so the effect reruns only when they change.
  const key = JSON.stringify(
    cards.flatMap((c) =>
      c.image && !prefetched.has(c.image) ? [[c.image, c.imageBackup ?? null]] : [],
    ),
  )
  useEffect(() => {
    if (key === '[]' || !window.matchMedia?.('(hover: hover) and (pointer: fine)').matches) return
    const run = () => {
      for (const [url, backup] of JSON.parse(key) as [string, string | null][]) {
        prefetch(url, backup ? () => prefetch(backup) : undefined)
      }
    }
    // Older Safari has no requestIdleCallback.
    const idle = 'requestIdleCallback' in window
    const handle = idle ? window.requestIdleCallback(run, { timeout: 2000 }) : setTimeout(run, 500)
    return () => (idle ? window.cancelIdleCallback(handle) : clearTimeout(handle))
  }, [key])
}
