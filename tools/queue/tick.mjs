// Ticks the open acceptance checkboxes in an issue body, except those whose text contains
// one of the `except` strings (case-insensitive).
export function tickBoxes(body, except = []) {
  const skip = except.map((e) => e.toLowerCase())
  return body.replace(/^(\s*[-*] )\[ \](.*)$/gm, (line, lead, rest) =>
    skip.some((e) => rest.toLowerCase().includes(e)) ? line : `${lead}[x]${rest}`,
  )
}
