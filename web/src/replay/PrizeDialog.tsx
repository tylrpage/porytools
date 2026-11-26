// The prize question (docs/live-import.md): your six prizes, the ones you took face up, the
// rest face down until you fill them in. Optional: Next works at any time.
import { useState } from 'react'
import type { PrizeQuestion } from '../game/solver.ts'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import Dialog from './Dialog.tsx'
import { cardName } from './steps.ts'

export default function PrizeDialog({
  question,
  filled,
  onChange,
  onHide,
  onReport,
}: {
  question: PrizeQuestion
  /** The prizes you filled in so far. */
  filled: string[]
  onChange(filled: string[]): void
  onHide(): void
  /** The card you remember isn't offered: report it (offering only what fits is the rule). */
  onReport(): void
}) {
  const v = useViewer()
  const [choosing, setChoosing] = useState(false)
  const label = (print: string) => `${cardName(v.db, print)} (${v.db.printLabel(print)})`
  const unknown = 6 - question.taken.length - filled.length

  if (choosing)
    return (
      <Dialog label="What was this prize?" className="options" onClose={onHide}>
        <h2>What was this prize?</h2>
        <p className="muted small">
          Cards the game still allows, with how many more of each could be among your unknown
          prizes.
        </p>
        <ul className="list-cards option-cards">
          {question.options.map(([print, count]) => (
            <li key={print}>
              <button
                type="button"
                className="option"
                aria-label={`${label(print)}, up to ${count}`}
                onClick={() =>
                  v.show({
                    kind: 'closeUp',
                    print,
                    confirm: {
                      confirmed: false,
                      onConfirm: () => {
                        onChange([...filled, print])
                        setChoosing(false)
                        v.closeShown()
                      },
                    },
                  })
                }
              >
                <CardFace db={v.db} print={print} />
                <span className="list-name">
                  {label(print)}
                  <span className="muted"> · up to {count}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
        <div className="paste-actions">
          <button type="button" onClick={onReport}>
            My card isn&apos;t here: report a problem
          </button>
          <button type="button" onClick={() => setChoosing(false)}>
            Back to your prizes
          </button>
        </div>
      </Dialog>
    )

  return (
    <Dialog label="Your prize cards" className="options" onClose={onHide}>
      <h2>Your prize cards</h2>
      <p className="muted small">
        Optional. Fill in any you know: it narrows later questions, and with all six known analysis
        knows your whole deck. Leave the rest face down.
      </p>
      <ul className="list-cards option-cards prize-cards">
        {question.taken.map((print, i) => (
          <li key={`t${i}`}>
            <button
              type="button"
              className="option"
              aria-label={`${label(print)}, you took it`}
              onClick={() => v.show({ kind: 'closeUp', print })}
            >
              <CardFace db={v.db} print={print} />
              <span className="list-name">
                {cardName(v.db, print)}
                <span className="muted"> · taken</span>
              </span>
            </button>
          </li>
        ))}
        {filled.map((print, i) => (
          <li key={`f${i}`}>
            <button
              type="button"
              className="option picked"
              aria-label={`${label(print)}, filled in`}
              onClick={() =>
                v.show({
                  kind: 'closeUp',
                  print,
                  confirm: {
                    confirmed: false,
                    label: 'Make unknown',
                    onConfirm: () => {
                      onChange(filled.filter((_, j) => j !== i))
                      v.closeShown()
                    },
                  },
                })
              }
            >
              <CardFace db={v.db} print={print} />
              <span className="list-name">
                {cardName(v.db, print)}
                <span className="muted"> · filled in</span>
              </span>
            </button>
          </li>
        ))}
        {Array.from({ length: Math.max(0, unknown) }, (_, i) => (
          <li key={`u${i}`}>
            <button
              type="button"
              className="option"
              aria-label="Unknown prize. Fill it in"
              disabled={question.options.length === 0}
              onClick={() => setChoosing(true)}
            >
              <CardFace db={v.db} print={null} />
              <span className="list-name muted">Unknown</span>
            </button>
          </li>
        ))}
      </ul>
      <div className="paste-actions">
        <button type="button" onClick={onHide}>
          Hide
        </button>
      </div>
    </Dialog>
  )
}
