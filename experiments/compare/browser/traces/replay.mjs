import { expand } from './traces.mjs'

const encoder = new TextEncoder()
const decoder = () => new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })

function text(s) {
  if (typeof s !== 'string' || /[\uD800-\uDFFF]/u.test(s)) throw new Error('invalid Unicode text')
  return s
}

function range(pair, limit) {
  return Array.isArray(pair) && pair.length === 2 && pair.every(Number.isSafeInteger) &&
    pair[0] >= 0 && pair[0] <= pair[1] && pair[1] <= limit
}

export function* frames({ cases, sameEnd }) {
  const names = new Set()
  const finalSources = new Set()
  const finalOutputs = new Set()
  for (const trace of cases) {
    const { name } = trace
    if (!name || names.has(name) || !trace.steps.length) throw new Error('invalid trace ' + name)
    names.add(name)
    const ids = new Set(['initial'])
    let md = text(expand(trace.initial))
    yield { name, id: 'initial', md, html: text(expand(trace.eof)) }
    for (const step of trace.steps) {
      const error = message => { throw new Error(name + '/' + step.id + ' ' + message) }
      if (!step.id || ids.has(step.id)) error('invalid frame id')
      ids.add(step.id)
      const raw = encoder.encode(md)
      if (!range(step.utf16, md.length) || !range(step.utf8, raw.length)) error('range')
      const [a, b] = step.utf16
      const [lo, hi] = step.utf8
      if (md.slice(a, b) !== step.remove) error('removed text')
      const bytes = encoder.encode(text(step.insert))
      if (decoder().decode(raw.subarray(0, lo)) !== md.slice(0, a) ||
          decoder().decode(raw.subarray(lo, hi)) !== step.remove ||
          decoder().decode(raw.subarray(hi)) !== md.slice(b)) error('coordinates')
      const chunks = []
      if (step.preview !== undefined || step.ends !== undefined) {
        if (typeof step.preview !== 'string' || !step.preview) error('append label')
        if (!Array.isArray(step.ends) || !step.ends.length) error('chunk list')
        if (a !== md.length || a !== b) error('append position')
        const stream = decoder()
        let start = 0
        let decoded = ''
        for (const end of step.ends) {
          if (!Number.isSafeInteger(end) || end <= start || end > bytes.length) error('chunk size')
          const chunk = bytes.subarray(start, end)
          chunks.push(chunk)
          decoded += stream.decode(chunk, { stream: true })
          start = end
        }
        if (start !== bytes.length || decoded + stream.decode() !== step.insert) error('wire data')
      }
      md = md.slice(0, a) + step.insert + md.slice(b)
      if (!Array.isArray(step.caret) || step.caret.length !== 2 ||
          step.caret[0] !== lo + bytes.length || step.caret[1] !== a + step.insert.length) error('caret')
      yield { name, id: step.id, step, chunks, md, html: text(expand(step.eof)) }
    }
    if (sameEnd.includes(name)) {
      finalSources.add(md)
      finalOutputs.add(expand(trace.steps.at(-1).eof))
    }
  }
  if (sameEnd.some(name => !names.has(name)) || finalSources.size !== 1 || finalOutputs.size !== 1) {
    throw new Error('final source or expected HTML mismatch')
  }
}

export function check(data, convert) {
  let count = 0
  for (const { name, id, md, html } of frames(data)) {
    const expected = encoder.encode(html)
    const actual = convert(md)
    if (!(actual instanceof Uint8Array)) throw new TypeError('convert must return UTF-8 bytes')
    let i = 0
    while (i < expected.length && actual[i] === expected[i]) i++
    if (i !== expected.length || i !== actual.length) throw new Error(name + '/' + id + ' HTML byte ' + i)
    count++
  }
  if (!count) throw new Error('no frames')
  return count
}
