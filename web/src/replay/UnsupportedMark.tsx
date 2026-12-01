import type { CardDb } from '../cards/db.ts'
import { isUnsupported } from '../cards/support.ts'

/**
 * Marks an unsupported card on the board and in the log: a circle with a slash in the card's
 * top left corner, drawn as SVG (docs/ux-guidelines.md, Icons). The button around the card
 * says "unsupported" in its label, and the close-up says which parts have no effect. Only
 * while the Analysis tab or sheet is open (the board gets the support data only then).
 */
export default function UnsupportedMark({ db, print }: { db: CardDb; print: string | null }) {
  if (!isUnsupported(db, print)) return null
  return (
    <span className="unsupported-mark" aria-hidden="true">
      <svg viewBox="0 0 16 16" focusable="false">
        <circle cx="8" cy="8" r="5.5" fill="none" stroke="currentColor" strokeWidth="2" />
        <path d="M4.2 11.8l7.6-7.6" stroke="currentColor" strokeWidth="2" />
      </svg>
    </span>
  )
}
