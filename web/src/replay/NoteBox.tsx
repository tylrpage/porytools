// A Note under a log entry: the box to write it in, or its text with Edit and Delete.
import { useEffect, useId, useRef, useState } from 'react'
import { MAX_NOTE } from './study.ts'

/** The count shows from here on (a tenth short of the limit). */
const COUNT_FROM = MAX_NOTE - MAX_NOTE / 10

export function NoteEditor({
  initial,
  onSave,
  onCancel,
}: {
  initial: string
  onSave(text: string): void
  onCancel(): void
}) {
  const [text, setText] = useState(initial)
  const id = useId()
  const box = useRef<HTMLTextAreaElement>(null)
  // Opens ready to type in.
  useEffect(() => box.current?.focus(), [])
  return (
    <div className="note-edit">
      <label htmlFor={id} className="visually-hidden">
        Note
      </label>
      <textarea
        id={id}
        value={text}
        maxLength={MAX_NOTE}
        rows={3}
        ref={box}
        onChange={(e) => setText(e.target.value)}
      />
      <div className="note-actions">
        {text.length >= COUNT_FROM && (
          <span className="muted small">
            {text.length}/{MAX_NOTE}
          </span>
        )}
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="primary"
          disabled={text.trim() === ''}
          onClick={() => onSave(text.trim())}
        >
          Save note
        </button>
      </div>
    </div>
  )
}

export function NoteView({
  text,
  onEdit,
  onDelete,
}: {
  text: string
  onEdit(): void
  onDelete(): void
}) {
  return (
    <div className="note">
      <p>{text}</p>
      <div className="note-actions">
        <button type="button" onClick={onEdit}>
          Edit note
        </button>
        <button type="button" onClick={onDelete}>
          Delete note
        </button>
      </div>
    </div>
  )
}
