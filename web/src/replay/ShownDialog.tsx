import { supportNote, unsupportedLabel } from '../cards/support.ts'
import UnsupportedMark from './UnsupportedMark.tsx'
import CardFace from './CardFace.tsx'
import { useViewer, type ListSection, type Shown } from './context.ts'
import Dialog from './Dialog.tsx'
import { cardName } from './steps.ts'

/** A close-up of one card (the small image scaled up), or a list of a pile's cards. */
export default function ShownDialog({ shown, onClose }: { shown: Shown; onClose: () => void }) {
  const { db } = useViewer()
  if (shown.kind === 'closeUp') {
    const name = cardName(db, shown.print)
    const note = supportNote(db, shown.print)
    return (
      <Dialog
        label={shown.print ? name : 'Unknown card'}
        className={shown.confirm ? 'closeup with-options' : 'closeup'}
        onClose={onClose}
      >
        {/* With options, they go beside the card (below it where there's no room), as Live
            lays out a selected card. */}
        <div className="closeup-body">
          <div className="closeup-card">
            <CardFace db={db} print={shown.print} alt={name} />
          </div>
          {shown.print === null && <p className="muted">Unknown card</p>}
          {shown.confirm && (
            <div className="closeup-confirm">
              {shown.confirm.confirmed ? (
                <p className="picked-note">Your pick</p>
              ) : (
                <button type="button" className="primary" onClick={shown.confirm.onConfirm}>
                  {shown.confirm.label ?? 'Confirm'}
                </button>
              )}
            </div>
          )}
        </div>
        {note && <p className="closeup-status">{note}</p>}
        <Sections sections={shown.sections ?? []} />
      </Dialog>
    )
  }
  return (
    <Dialog label={shown.title} className="card-list" onClose={onClose}>
      <h2>{shown.title}</h2>
      <Sections sections={shown.sections} />
    </Dialog>
  )
}

function Sections({ sections }: { sections: ListSection[] }) {
  const { db, show } = useViewer()
  return sections.map((s, i) => (
    <section key={i} className="list-section">
      {s.label && <h3>{s.label}</h3>}
      {s.lines?.map((line) => (
        <p key={line} className="list-line muted">
          {line}
        </p>
      ))}
      {s.items.length > 0 && (
        <ul className="list-cards">
          {s.items.map((item, j) => {
            const name = item.print === null ? 'Unknown' : cardName(db, item.print)
            return (
              <li key={j}>
                <button
                  type="button"
                  aria-label={`${item.count > 1 ? `${item.count} × ` : ''}${name}${unsupportedLabel(db, item.print)}`}
                  disabled={item.print === null}
                  onClick={() => show({ kind: 'closeUp', print: item.print })}
                >
                  <CardFace db={db} print={item.print} />
                  <UnsupportedMark db={db} print={item.print} />
                  <span className="list-name">
                    {item.count > 1 && <strong>{item.count} × </strong>}
                    {name}
                  </span>
                </button>
              </li>
            )
          })}
        </ul>
      )}
      {s.note && <p className="muted">{s.note}</p>}
      {s.items.length === 0 && !s.note && <p className="muted">None</p>}
    </section>
  ))
}
