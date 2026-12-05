// The review sheet: every card whose effect is still a draft, its printed text beside what
// porytools does with it (the card file's comment and `card!` block, or the template its
// text matched) and the tests it passes, for the owner to review in batches.

import type { Card } from '../../src/cards/types.ts'

/** What a card file says, as the sheet shows it. */
export interface CardFile {
  print: string
  review: string
  /** The comment above `card!`, without its `//`. */
  comment: string
  /** The `card! { … }` block. */
  effect: string
  /** Its tests' names, in order. */
  tests: string[]
}

/** A card file's parts, or nothing for a file with no `card!` block. */
export function cardFile(source: string): CardFile | undefined {
  const text = source.replace(/\r\n/g, '\n')
  const start = text.indexOf('card! {')
  if (start < 0) return undefined
  const end = text.indexOf('\n}', start)
  const effect = text.slice(start, end + 2)
  const comment = text
    .slice(0, start)
    .split('\n')
    .filter((l) => l.startsWith('//'))
    .map((l) => l.replace(/^\/\/ ?/, ''))
    .join('\n')
  const tests = [...text.matchAll(/#\[test\]\s*(?:#\[[^\]]*\]\s*)*fn (\w+)/g)].map((m) => m[1])
  return {
    print: /print: "([^"]+)"/.exec(effect)?.[1] ?? '',
    review: /review: (\w+)/.exec(effect)?.[1] ?? '',
    comment,
    effect,
    tests,
  }
}

/** A test's name as a sentence: `nest_ball_benches_a_basic` → "Nest ball benches a basic." */
export function testSentence(name: string): string {
  const words = name.replace(/_/g, ' ')
  return words.charAt(0).toUpperCase() + words.slice(1) + '.'
}

const escape = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

/** The card's printed text, one line per Ability, attack or rule. */
function printed(card: Card): string[] {
  if (card.kind === 'pokemon') {
    return [
      ...card.abilities.map((a) => `Ability: ${a.name}. ${a.text}`),
      ...card.attacks.map(
        (a) =>
          `${a.name} {${a.cost.map((c) => c.charAt(0)).join('')}}${a.damage ? ` ${a.damage}` : ''}${a.text ? `: ${a.text}` : ''}`,
      ),
    ]
  }
  return card.rules
}

/** The sheet as an HTML page: one entry per draft card, in print order. */
export function sheet(drafts: string[], cards: Card[], files: CardFile[]): string {
  const entries = drafts.map((print) => {
    const card = cards.find((c) => c.id === print)
    const file = files.find((f) => f.print === print)
    const name = card?.name ?? print
    const image = card?.image
      ? `<img src="${escape(card.image)}" alt="${escape(name)}" width="180">`
      : ''
    const text = card
      ? printed(card)
          .map((l) => `<li>${escape(l)}</li>`)
          .join('')
      : ''
    const how = file
      ? `${file.comment ? `<p class="comment">${escape(file.comment).replace(/\n/g, '<br>')}</p>` : ''}<pre>${escape(file.effect)}</pre>`
      : "<p>No card file: worked out from the card's text by an approved template.</p>"
    const tests = file
      ? `<ul>${file.tests.map((t) => `<li>${escape(testSentence(t))}</li>`).join('')}</ul>`
      : '<p>Covered by the template’s tests.</p>'
    return `<section>
<div class="card">${image}</div>
<div>
<h2>${escape(name)} <small>${escape(print)}</small></h2>
<h3>Printed</h3><ul>${text}</ul>
<h3>What porytools does</h3>${how}
<h3>Tested</h3>${tests}
</div>
</section>`
  })
  return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>porytools review sheet: ${drafts.length} draft cards</title>
<style>
body { font: 15px/1.5 system-ui, sans-serif; max-width: 980px; margin: 2rem auto; padding: 0 1rem; color: #222; }
section { display: grid; grid-template-columns: 200px 1fr; gap: 1.5rem; border-top: 1px solid #ccc; padding: 1.5rem 0; }
h2 { margin: 0; } small { color: #777; font-weight: normal; }
h3 { margin: 1rem 0 .25rem; font-size: .85rem; text-transform: uppercase; color: #666; }
pre { background: #f5f5f5; padding: .75rem; overflow-x: auto; font-size: 13px; }
.comment { color: #444; font-style: italic; }
footer { color: #777; font-size: .85rem; border-top: 1px solid #ccc; padding-top: 1rem; }
</style>
</head>
<body>
<h1>Review sheet: ${drafts.length} draft cards</h1>
<p>Each card's printed text beside what porytools does with it. Tell Claude which are right (they become Verified) and what's wrong with the others.</p>
${entries.join('\n')}
<footer>Not affiliated with Nintendo, The Pokémon Company, Creatures or GAME FREAK. Card images link to TCGdex.</footer>
</body>
</html>
`
}
