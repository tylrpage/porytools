// Playback icons as inline SVG, not emoji or symbol characters: those draw differently per
// device (iOS turns some into colour emoji). They take the text colour and size, and the
// buttons' aria-label names them.

const paths = {
  prevTurn: 'M2.5 3h2v10h-2zM13.5 3v10L9 8zM9 3v10L4.5 8z',
  prev: 'M11 3v10L5 8z',
  next: 'M5 3v10l6-5z',
  note: 'M3 2h10v8.5L9.5 14H3zM9 14v-4h4z',
  goal: 'M3 2h1.5v12H3zM5 2.5h8l-2 3 2 3H5z',
  nextTurn: 'M11.5 3h2v10h-2zM2.5 3v10L7 8zM7 3v10l4.5-5z',
}

export type IconName = keyof typeof paths

/** Decorative unless given a `label`, which names it for screen readers. */
export default function Icon({ name, label }: { name: IconName; label?: string }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 16 16"
      role={label ? 'img' : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      focusable="false"
    >
      <path d={paths[name]} fill="currentColor" />
    </svg>
  )
}
