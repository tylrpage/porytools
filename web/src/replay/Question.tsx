// An import question (docs/live-import.md, Question screen): the banner that replaces the
// toolbar, and the dialog for options that aren't cards on the board (a print).
import type { Pick } from '../game/types/Pick'
import type { Question } from '../game/types/Question'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import Dialog from './Dialog.tsx'
import { cardName } from './steps.ts'

/** The question on screen and what the banner's buttons do. */
export interface Asking {
  question: Question
  /** 0-based. */
  index: number
  count: number
  /** The confirmed pick, if any. */
  picked: Pick | null
  confirm(pick: Pick): void
  back(): void
  next(): void
  startOver(): void
}

export function QuestionBanner({
  asking,
  onShowOptions,
}: {
  asking: Asking
  /** Set for dialog questions. */
  onShowOptions?: () => void
}) {
  const { question: q, index, count, picked } = asking
  const last = index === count - 1
  return (
    <section className="question-banner" aria-label="Import question">
      <button type="button" onClick={asking.back} disabled={index === 0}>
        Back
      </button>
      <div className="question-text">
        <strong>{q.prompt}</strong>
        <span className="question-line">{q.text}</span>
      </div>
      <span className="question-count">
        {index + 1} of {count}
      </span>
      {onShowOptions && (
        <button type="button" onClick={onShowOptions}>
          Show options
        </button>
      )}
      <button
        type="button"
        className={picked === null ? undefined : 'primary'}
        disabled={picked === null}
        onClick={asking.next}
      >
        {last ? 'Finish' : 'Next'}
      </button>
      <button type="button" onClick={asking.startOver}>
        Start over
      </button>
    </section>
  )
}

/** The options as card images; tapping one opens its close-up with Confirm. */
export function OptionsDialog({
  asking,
  printOf,
  onHide,
}: {
  asking: Asking
  /** The card an option shows. */
  printOf(pick: Pick): string | null
  onHide(): void
}) {
  const v = useViewer()
  const { question: q, picked } = asking
  return (
    <Dialog label={q.prompt} className="options" onClose={onHide}>
      <h2>{q.prompt}</h2>
      <p className="muted small question-line">{q.text}</p>
      <ul className="list-cards option-cards">
        {q.options.map((pick) => {
          const print = printOf(pick)
          const isPicked = picked === pick
          // With the print: options are often same-name cards (two Applin).
          const name = print
            ? `${cardName(v.db, print)} (${v.db.printLabel(print)})`
            : cardName(v.db, print)
          return (
            <li key={String(pick)}>
              <button
                type="button"
                className={isPicked ? 'option picked' : 'option'}
                aria-label={`${name}${isPicked ? ', your pick' : ''}`}
                onClick={() =>
                  v.show({
                    kind: 'closeUp',
                    print,
                    confirm: { confirmed: isPicked, onConfirm: () => asking.confirm(pick) },
                  })
                }
              >
                <CardFace db={v.db} print={print} />
                <span className="list-name">{name}</span>
                {isPicked && <span className="pick-tag picked">Picked</span>}
              </button>
            </li>
          )
        })}
      </ul>
      <div className="paste-actions">
        <button type="button" onClick={onHide}>
          Hide
        </button>
      </div>
    </Dialog>
  )
}
