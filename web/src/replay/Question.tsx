// An import question (docs/live-import.md, Question screen): the banner that replaces the
// toolbar, and the dialog for options that aren't cards on the board (a print).
import { useBalancedGrid } from '../components/useBalancedGrid.ts'
import type { Pick } from '../game/types/Pick'
import type { PrintsQuestion } from '../game/types/PrintsQuestion'
import type { Question } from '../game/types/Question'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
import Dialog from './Dialog.tsx'
import { cardName } from './steps.ts'

/** One step of an import (the prize question or a card question), as the banner shows it. */
export interface BannerStep {
  prompt: string
  /** The Live log line it comes from. */
  line?: string
  /** 0-based. */
  index: number
  count: number
  /** Something is confirmed (or nothing needs to be): Next is enabled and highlighted. */
  ready: boolean
  back(): void
  next(): void
  /** "Show options" / "Show prizes", for steps answered in a dialog. */
  showOptions?: { label: string; open(): void }
  startOver(): void
  report(): void
}

/** A card question: what it asks and the pick so far. */
export interface Asking {
  question: Question
  /** The confirmed pick, if any. */
  picked: Pick | null
  confirm(pick: Pick): void
}

export function QuestionBanner({ step }: { step: BannerStep }) {
  const last = step.index === step.count - 1
  return (
    <section className="question-banner" aria-label="Import question">
      <button type="button" onClick={step.back} disabled={step.index === 0}>
        Back
      </button>
      <div className="question-text">
        <strong>{step.prompt}</strong>
        {step.line && <span className="question-line">{step.line}</span>}
      </div>
      <span className="question-count">
        {step.index + 1} of {step.count}
      </span>
      {step.showOptions && (
        <button type="button" onClick={step.showOptions.open}>
          {step.showOptions.label}
        </button>
      )}
      <button
        type="button"
        className={step.ready ? 'primary' : undefined}
        disabled={!step.ready}
        onClick={step.next}
      >
        {last ? 'Finish' : 'Next'}
      </button>
      <button type="button" onClick={step.report}>
        Report a problem
      </button>
      <button type="button" onClick={step.startOver}>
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
  onReport,
}: {
  asking: Asking
  /** The card an option shows. */
  printOf(pick: Pick): string | null
  onHide(): void
  /** None of the options is right: report it. */
  onReport(): void
}) {
  const v = useViewer()
  const { question: q, picked } = asking
  const grid = useBalancedGrid<HTMLUListElement>(q.options.length)
  return (
    <Dialog
      label={q.prompt}
      className="options"
      onClose={onHide}
      closeText="Hide"
      actions={
        <button type="button" onClick={onReport}>
          None of these: report a problem
        </button>
      }
    >
      <h2>{q.prompt}</h2>
      <p className="muted small question-line">{q.text}</p>
      <ul ref={grid.ref} className="list-cards option-cards">
        {/* Prints newest first; copies (instances) keep the importer's order. */}
        {(q.options.every((o) => typeof o === 'string')
          ? v.db.newestFirst(q.options, printOf)
          : q.options
        ).map((pick) => {
          const print = printOf(pick)
          const isPicked = picked === pick
          // With the print: options are often same-name cards (two Applin).
          const name = print
            ? `${cardName(v.db, print)} (${v.db.printLabel(print)})`
            : cardName(v.db, print)
          return (
            <li key={String(pick)} style={grid.itemStyle}>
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
    </Dialog>
  )
}

/** The opponent's prints question: pick one or more. Tapping an option opens its close-up,
 *  whose button adds it to the picks or removes it. */
export function PrintsDialog({
  question: q,
  picked,
  problem,
  onChange,
  onHide,
  onReport,
}: {
  question: PrintsQuestion
  picked: string[]
  /** The picks don't fit the whole game (checked as you pick). */
  problem: string | null
  onChange(picked: string[]): void
  onHide(): void
  /** None of the options is right: report it. */
  onReport(): void
}) {
  const v = useViewer()
  const grid = useBalancedGrid<HTMLUListElement>(q.options.length)
  return (
    <Dialog
      label={q.prompt}
      className="options"
      onClose={onHide}
      closeText="Hide"
      actions={
        <button type="button" onClick={onReport}>
          My card isn&apos;t here: report a problem
        </button>
      }
    >
      <h2>{q.prompt}</h2>
      <p className="muted small">
        Pick every one you saw. One settles all their {q.name} questions.
      </p>
      <output className="problem error">{problem}</output>
      <ul ref={grid.ref} className="list-cards option-cards">
        {v.db.newestFirst(q.options).map((print) => {
          const isPicked = picked.includes(print)
          const name = `${cardName(v.db, print)} (${v.db.printLabel(print)})`
          return (
            <li key={print} style={grid.itemStyle}>
              <button
                type="button"
                className={isPicked ? 'option picked' : 'option'}
                aria-label={`${name}${isPicked ? ', picked' : ''}`}
                onClick={() =>
                  v.show({
                    kind: 'closeUp',
                    print,
                    confirm: {
                      confirmed: false,
                      label: isPicked ? 'Remove' : 'Add',
                      onConfirm: () => {
                        // In the card data's order, so the same picks are the same answer.
                        onChange(
                          q.options.filter((o) => (o === print ? !isPicked : picked.includes(o))),
                        )
                        v.closeShown()
                      },
                    },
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
    </Dialog>
  )
}
