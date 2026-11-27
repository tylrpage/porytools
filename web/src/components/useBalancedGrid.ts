// Option grids with rows as equal as possible and a short last row centred
// (docs/ux-guidelines.md, General). The grid is a centred, wrapping flex row; this picks the
// item width.
import { useLayoutEffect, useRef, useState, type CSSProperties } from 'react'

const CARD_RATIO = 337 / 245

export interface GridLayout {
  columns: number
  rows: number
  /** Item width in px. */
  width: number
}

/**
 * The layout for `count` card-shaped items in `width` × `height` px with `gap` between them,
 * each item a card plus `label` px of text. Picks the row count that gives the biggest cards
 * fitting both ways (so 6 prizes come out 3×2 on a wide screen, 2×3 on a tall one), then
 * spreads the items evenly over those rows. If nothing fits the height at `min` px or more
 * (a long list), it ignores the height and uses as many columns as fit at `min` px.
 */
export function balancedLayout(
  count: number,
  width: number,
  height: number,
  { min, max, gap, label }: { min: number; max: number; gap: number; label: number },
): GridLayout {
  const n = Math.max(1, count)
  const across = (cols: number) => (width - gap * (cols - 1)) / cols
  let best: GridLayout | null = null
  for (let rows = 1; rows <= n; rows++) {
    const columns = Math.ceil(n / rows)
    if (Math.ceil(n / columns) !== rows) continue
    const tall = ((height - gap * (rows - 1)) / rows - label) / CARD_RATIO
    const w = Math.min(max, across(columns), tall)
    if (w >= min && (!best || w > best.width + 0.5)) best = { columns, rows, width: w }
  }
  if (best) return best
  const fit = Math.max(1, Math.min(n, Math.floor((width + gap) / (min + gap))))
  const rows = Math.ceil(n / fit)
  const columns = Math.ceil(n / rows)
  return { columns, rows, width: Math.min(max, across(columns)) }
}

/**
 * Lays out a list of `count` options in a dialog. Give the returned `ref` to the list and
 * `itemStyle` to each item. The height available is what's left of the window below the
 * list's top inside its dialog, so the whole grid fits without scrolling when it can.
 */
export function useBalancedGrid<T extends HTMLElement>(
  count: number,
  opts: { min?: number; max?: number; gap?: number; label?: number } = {},
) {
  const { min = 112, max = 200, gap = 10, label = 36 } = opts
  const ref = useRef<T>(null)
  const [layout, setLayout] = useState<GridLayout | null>(null)

  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const measure = () => {
      const width = el.clientWidth
      if (width === 0) return
      const dialog = el.closest('dialog')
      // The dialog may be at most the window less 2rem; keep its padding below the list.
      const above = dialog
        ? el.getBoundingClientRect().top - dialog.getBoundingClientRect().top + dialog.scrollTop
        : el.getBoundingClientRect().top
      const height = window.innerHeight - 32 - above - 20
      const next = balancedLayout(count, width, height, { min, max, gap, label })
      setLayout((old) =>
        old &&
        old.columns === next.columns &&
        old.rows === next.rows &&
        Math.abs(old.width - next.width) < 0.5
          ? old
          : next,
      )
    }
    measure()
    // jsdom (tests) has no ResizeObserver; the window's resize covers most changes anyway.
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(measure)
    observer?.observe(el)
    window.addEventListener('resize', measure)
    return () => {
      observer?.disconnect()
      window.removeEventListener('resize', measure)
    }
  }, [count, min, max, gap, label])

  const itemStyle: CSSProperties | undefined = layout
    ? { width: `${Math.floor(layout.width)}px` }
    : undefined
  return { ref, layout, itemStyle, gap }
}
