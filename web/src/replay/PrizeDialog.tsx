// The prize question (docs/live-import.md): your six prizes, the ones you took face up, the
// rest face down until you fill them in. Optional: Next works at any time.
import { useState } from 'react'
import { useBalancedGrid } from '../components/useBalancedGrid.ts'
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
  const prizes = useBalancedGrid<HTMLUListElement>(6)
  const options = useBalancedGrid<HTMLUListElement>(question.options.length)

  if (choosing)
    return (
      <Dialog
        label="What was this prize?"
        className="options"
        onClose={onHide}
        closeText="Hide"
        actions={
          <>
            <button type="button" onClick={() => setChoosing(false)}>
              Back to your prizes
            </button>
            <button type="button" onClick={onReport}>
              My card isn&apos;t here: report a problem
            </button>
          </>
        }
      >
        <h2>What was this prize?</h2>
        <p className="muted small">
          Cards the game still allows, with how many more of each could be among your unknown
          prizes.
        </p>
        <ul ref={options.ref} className="list-cards option-cards">
          {question.options.map(([print, count]) => (
            <li key={print} style={options.itemStyle}>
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
      </Dialog>
    )

  return (
    <Dialog
      label="Your prize cards"
      className="options"
      onClose={onHide}
      closeText="Hide"
      actions={
        <button type="button" onClick={onReport}>
          Report a problem
        </button>
      }
    >
      <h2>Your prize cards</h2>
      <p className="muted small">
        Optional. Fill in any you know: it narrows later questions and makes analysis more accurate.
        Leave the rest face down.
      </p>
      <ul ref={prizes.ref} className="list-cards option-cards prize-cards">
        {question.taken.map((print, i) => (
          <li key={`t${i}`} style={prizes.itemStyle}>
            <button
              type="button"
              className="option"
              aria-label={`${label(print)}, you took it`}
              onClick={() => v.show({ kind: 'closeUp', print })}
            >
              <CardFace db={v.db} print={print} />
              <span className="list-name">
                {cardName(v.db, print)}
                <span className="option-status">Taken</span>
              </span>
            </button>
          </li>
        ))}
        {filled.map((print, i) => (
          <li key={`f${i}`} style={prizes.itemStyle}>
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
                <span className="option-status">Filled in</span>
              </span>
            </button>
          </li>
        ))}
        {Array.from({ length: Math.max(0, unknown) }, (_, i) => (
          <li key={`u${i}`} style={prizes.itemStyle}>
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
    </Dialog>
  )
}
