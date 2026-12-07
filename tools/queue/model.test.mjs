// Run: node --test tools/queue/model.test.mjs
import assert from 'node:assert/strict'
import test from 'node:test'
import { modelFor, parseChoice } from './model.mjs'

const config = {
  model: 'opus',
  modelLabels: { sonnet: 'sonnet' },
  modelChoice: { classifier: 'haiku', models: ['sonnet', 'opus'], rules: 'Sonnet for routine work.' },
}
const issue = { labels: ['queued'], title: 'Docs touch-up', body: '- [ ] done' }

test('the classifier picks the model, seeing the rules and the ticket', () => {
  let seen = ''
  const r = modelFor(issue, config, (prompt) => ((seen = prompt), 'Sonnet\n'))
  assert.equal(r.model, 'sonnet')
  assert.match(seen, /Sonnet for routine work/)
  assert.match(seen, /Docs touch-up/)
})

test('a model label wins without asking the classifier', () => {
  const r = modelFor({ ...issue, labels: ['sonnet'] }, config, () => assert.fail('asked'))
  assert.equal(r.model, 'sonnet')
})

test('a failing or off-list classifier falls back to the default', () => {
  assert.equal(modelFor(issue, config, () => { throw new Error('timeout') }).model, 'opus')
  assert.equal(modelFor(issue, config, () => 'gpt-5').model, 'opus')
  assert.equal(modelFor(issue, { model: 'opus' }, () => 'sonnet').model, 'opus')
})

test('parseChoice takes the last allowed word', () => {
  assert.equal(parseChoice('Not opus-level work, so: sonnet.', ['sonnet', 'opus']), 'sonnet')
  assert.equal(parseChoice('', ['sonnet']), undefined)
})
