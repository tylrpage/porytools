/** "42.1%", with "<0.1%" / ">99.9%" so tiny chances don't round to a misleading 0 or 100. */
export function percent(p: number): string {
  if (Number.isNaN(p)) return '—'
  if (p <= 0) return '0%'
  if (p >= 1) return '100%'
  if (p < 0.0005) return '<0.1%'
  if (p > 0.9995) return '>99.9%'
  return `${(p * 100).toFixed(1)}%`
}

/** "64%": whole percents, with "<1%" and ">99%"; 0% and 100% only when exact
 *  (docs/ux-guidelines.md, Numbers never claim more than they are). */
export function wholePercent(p: number): string {
  if (p <= 0) return '0%'
  if (p >= 1) return '100%'
  const n = Math.round(p * 100)
  if (n < 1) return '<1%'
  if (n > 99) return '>99%'
  return `${n}%`
}
