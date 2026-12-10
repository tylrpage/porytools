// The estimated time left while a goal runs (docs/solver.md, "Running it"; docs/ux-guidelines.md):
// the solver reports the share of the run finished, and the time taken divided by it is the
// whole run's time. Rough at first, so nothing until the share means something, and rounded.

/** The share finished before an estimate shows: below it the estimate swings too much. */
export const SHOWN_FROM = 0.05

/** The estimated time left, in words ("about 20 s left"), or nothing yet. `since`: when the run
 *  started; `share` finished as reported at `at`; `now`, all in ms. */
export function timeLeft(
  since: number,
  report: { share: number; at: number } | undefined,
  now: number,
): string | undefined {
  if (!report || report.share < SHOWN_FROM) return undefined
  const whole = (report.at - since) / Math.min(report.share, 1)
  const left = (since + whole - now) / 1000
  return `${roughly(left)} left`
}

/** Seconds left, rounded the way a wait is said. */
function roughly(seconds: number): string {
  if (seconds < 10) return 'a few seconds'
  if (seconds < 60) return `about ${Math.round(seconds / 5) * 5} s`
  const minutes = Math.round(seconds / 60)
  return minutes === 1 ? 'about a minute' : `about ${minutes} min`
}
