// Which model a queued issue runs on: a model label the owner added (e.g. `sonnet`) wins;
// otherwise a cheap model reads the ticket against the config's `modelChoice.rules` and picks
// one of `modelChoice.models`; if that fails or gives anything else, the config's `model`.
export function modelFor({ labels, title, body }, config, classify) {
  for (const [label, model] of Object.entries(config.modelLabels ?? {})) {
    if (labels.includes(label)) return { model, why: `label ${label}` }
  }
  const choice = config.modelChoice
  if (choice && classify) {
    try {
      const picked = parseChoice(classify(choicePrompt({ title, body }, choice)), choice.models)
      if (picked) return { model: picked, why: `chosen by ${choice.classifier}` }
    } catch {
      // classifier unavailable or timed out: fall back to the default
    }
  }
  return { model: config.model, why: 'default' }
}

export function choicePrompt({ title, body }, choice) {
  return [
    `Pick the model for an unattended coding session that will build this ticket.`,
    `Answer with exactly one word, one of: ${choice.models.join(', ')}.`,
    `Rules:\n${choice.rules}`,
    `Ticket title: ${title}\n\n${body ?? ''}`,
  ].join('\n\n')
}

// The last allowed model word in the answer (a model may explain before answering).
export function parseChoice(answer, models) {
  const words = (answer ?? '').toLowerCase().match(/[a-z0-9-]+/g) ?? []
  return words.filter((w) => models.includes(w)).pop()
}
