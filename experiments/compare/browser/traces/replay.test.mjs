import assert from 'node:assert/strict'
import test from 'node:test'
import { frames } from './replay.mjs'
import { traces } from './traces.mjs'

test('reject lost chunks and coordinates that slicing would coerce', () => {
  const data = traces(1)
  const first = data.cases.find(c => c.name === 'stream-definition').steps[0]
  assert.doesNotThrow(() => Array.from(frames(data)))
  const reject = (change, pattern) => {
    const copy = structuredClone(data)
    change(copy.cases.find(c => c.name === 'stream-definition').steps[0])
    assert.throws(() => Array.from(frames(copy)), pattern)
  }
  assert.deepEqual(first.utf8, [0, 0])
  reject(step => { step.utf8 = [1, 1]; step.caret[0]++ }, /range/)
  reject(step => { step.utf16 = [-1, 0] }, /range/)
  reject(step => { delete step.ends }, /chunk list/)
  reject(step => { delete step.preview }, /append label/)
  reject(step => { step.ends[0] += 0.5 }, /chunk size/)
})

test('reject an isolated surrogate before UTF-8 replacement', () => {
  const step = {
    id: 'edit', utf8: [0, 0], utf16: [0, 0], remove: '', insert: '\ud800',
    caret: [3, 1], eof: [[1, '<p>\ufffd</p>\n']],
  }
  const trace = { name: 'probe', initial: [], eof: [], steps: [step] }
  assert.throws(() => Array.from(frames({ cases: [trace], sameEnd: ['probe'] })), /Unicode/)
})

test('reject coordinates inside a code point even when both ranges fit', () => {
  const step = {
    id: 'edit', utf8: [2, 2], utf16: [1, 1], remove: '', insert: 'x',
    caret: [3, 2], eof: [[1, '<p>🌏x</p>\n']],
  }
  const trace = { name: 'probe', initial: [[1, '🌏']], eof: [[1, '<p>🌏</p>\n']], steps: [step] }
  assert.throws(() => Array.from(frames({ cases: [trace], sameEnd: ['probe'] })), TypeError)
})
