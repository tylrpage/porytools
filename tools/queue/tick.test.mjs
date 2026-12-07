// Run: node --test tools/queue/tick.test.mjs
import assert from 'node:assert/strict'
import test from 'node:test'
import { tickBoxes } from './tick.mjs'

const body = '- [ ] one\n- [x] two\n  * [ ] three (owner accepts)\nplain [ ] text\n'

test('ticks every open box', () => {
  assert.equal(
    tickBoxes(body),
    '- [x] one\n- [x] two\n  * [x] three (owner accepts)\nplain [ ] text\n',
  )
})

test('--except leaves boxes whose text contains it, case-insensitively', () => {
  assert.equal(
    tickBoxes(body, ['OWNER accepts']),
    '- [x] one\n- [x] two\n  * [ ] three (owner accepts)\nplain [ ] text\n',
  )
})

test('an except that matches nothing changes nothing extra', () => {
  assert.equal(tickBoxes(body, ['zzz']), tickBoxes(body))
})
