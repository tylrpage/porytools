// An import question (docs/live-import.md, Question screen): the banner that replaces the
// toolbar, and the panel that takes the board's place for options that aren't cards on the
// board (a print).
import { useId, type ReactNode } from 'react'
import { useBalancedGrid } from '../components/useBalancedGrid.ts'
import type { Pick } from '../game/types/Pick'
import type { PrintsQuestion } from '../game/types/PrintsQuestion'
import type { Question } from '../game/types/Question'
import CardFace from './CardFace.tsx'
import { useViewer } from './context.ts'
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
  /** Picks the first options that fit the game and moves on; absent where nothing needs
   *  picking. */
  skip?(): void
  /** A skip is still finding options that fit. */
  skipping?: boolean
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

/** Switches between a question's panel and the board, for questions answered in a panel. */
export interface PanelToggle {
  board: boolean
  toggle(): void
}

export function QuestionBanner({ step, view }: { step: BannerStep; view?: PanelToggle }) {
  const last = step.index === step.count - 1
  const tip = useId()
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
      {view && (
        <button type="button" aria-pressed={view.board} onClick={view.toggle}>
          {view.board ? 'Show question' : 'Show board'}
        </button>
      )}
      {step.skip && (
        <span className="banner-tip-wrap">
          <button
            type="button"
            aria-describedby={tip}
            disabled={step.skipping}
            onClick={step.skip}
            onKeyDown={(e) => {
              if (e.key === 'Escape') e.currentTarget.blur()
            }}
          >
            {step.skipping ? 'Skipping…' : 'Skip'}
          </button>
          <span role="tooltip" id={tip} className="banner-tip">
            Picks the first options that make a valid game, and moves on. Use it if you don&apos;t
            care about recreating the game perfectly.
          </span>
        </span>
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

/** A question answered off the board, in the board's place: its actions on top, in reach
 *  above a long list of options. The banner already shows the question, so the title is
 *  shown only with `heading` (a step within the question). */
export function QuestionPanel({
  title,
  heading,
  actions,
  children,
}: {
  title: string
  heading?: boolean
  actions: ReactNode
  children: ReactNode
}) {
  return (
    <section className="question-panel" aria-label={title}>
      <div className="question-panel-bar">
        {heading && <h2>{title}</h2>}
        {actions}
      </div>
      {children}
    </section>
  )
}

/** The options as card images; tapping one opens its close-up with Confirm. */
export function OptionsPanel({
  asking,
  printOf,
  onReport,
}: {
  asking: Asking
  /** The card an option shows. */
  printOf(pick: Pick): string | null
  /** None of the options is right: report it. */
  onReport(): void
}) {
  const v = useViewer()
  const { question: q, picked } = asking
  const grid = useBalancedGrid<HTMLUListElement>(q.options.length)
  return (
    <QuestionPanel
      title={q.prompt}
      actions={
        <button type="button" onClick={onReport}>
          None of these: report a problem
        </button>
      }
    >
      <p className="muted small question-line">{q.text}</p>
      <ul ref={grid.ref} style={grid.listStyle} className="list-cards option-cards">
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
    </QuestionPanel>
  )
}

/** The opponent's prints question: pick one or more. Tapping an option opens its close-up,
 *  whose button adds it to the picks or removes it. */
export function PrintsPanel({
  question: q,
  picked,
  problem,
  onChange,
  onReport,
}: {
  question: PrintsQuestion
  picked: string[]
  /** The picks don't fit the whole game (checked as you pick). */
  problem: string | null
  onChange(picked: string[]): void
  /** None of the options is right: report it. */
  onReport(): void
}) {
  const v = useViewer()
  const grid = useBalancedGrid<HTMLUListElement>(q.options.length)
  return (
    <QuestionPanel
      title={q.prompt}
      actions={
        <button type="button" onClick={onReport}>
          My card isn&apos;t here: report a problem
        </button>
      }
    >
      <p className="muted small">Pick every one you saw your opponent play.</p>
      <output className="problem error">{problem}</output>
      <ul ref={grid.ref} style={grid.listStyle} className="list-cards option-cards">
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
    </QuestionPanel>
  )
}
