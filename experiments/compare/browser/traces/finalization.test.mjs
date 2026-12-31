import { deepEqual, equal, throws } from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import test from 'node:test'
import { readRevisions } from '../../../web/revisions.js'
import { frames } from './replay.mjs'
import { traces } from './traces.mjs'

function binary(base, build) {
  const wasm = new URL(base + '_bg.wasm', import.meta.url)
  if (!existsSync(wasm) || !existsSync(new URL(base + '.js', import.meta.url))) {
    throw new Error('缺少 ' + base + ' 的 JS 或 Wasm 产物，请先按 ' + build + ' 构建')
  }
  return readFileSync(wasm)
}

const web = binary('../../../web/target/web/blunt_web_check', 'experiments/web/README.md')
const full = binary('../target/web/blunt', 'experiments/compare/build.ps1 -Browser')
const { initSync, Revisions } = await import('../../../web/target/web/blunt_web_check.js')
initSync({ module: web })
const { StrongPreview } = await import('../../../web/preview.js')
const { loadBlunt } = await import('../bridge.mjs')
const blunt = await loadBlunt(full)
const utf8 = new TextEncoder()
const segmenter = new Intl.Segmenter('zh', { granularity: 'grapheme' })
const track = [...frames(traces())].filter(f => f.name === 'stream-definition')
deepEqual(track.map(f => f.id), [
  'initial', 'split-unicode', 'open', 'close', 'show-literal', 'partial-definition', 'title',
])

function firstParagraph({ characters, strongStart, strongEnd }) {
  const chars = characters.slice()
  if (strongStart !== Infinity) {
    chars.splice(strongEnd, 0, '</strong>')
    chars.splice(strongStart, 0, '<strong>')
  }
  return chars.length ? '<p>' + chars.join('') + '</p>\n' : ''
}

for (const stop of track) test('stream-definition EOF / ' + stop.id, t => {
  const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })
  const preview = new StrongPreview(stop.md.length, segmenter)
  const index = new Revisions()
  t.after(() => preview.dispose())
  t.after(() => index.free())
  const wire = []
  let raw = '', first = '', second = ''
  function confirm() {
    equal(index.define(raw.split('\r\n\r\n')[2]), true)
    const touched = []
    readRevisions(index.flush(1), (id, html) => {
      second = html
      touched.push(id)
    })
    deepEqual(touched, [0])
    equal(index.pending(), 0)
  }

  for (const frame of track) {
    const { id, chunks = [] } = frame
    for (const chunk of chunks) {
      wire.push(chunk)
      raw += decoder.decode(chunk, { stream: true })
      if (['split-unicode', 'open', 'close'].includes(id)) {
        first = raw
        preview.advance(first, false)
      } else if (id === 'partial-definition' || id === 'title') {
        equal(index.pending(), 0)
        equal(second, '<p>[题][id] 后</p>\n')
      }
    }
    equal(raw, frame.md)
    if (id === 'show-literal') second = index.paragraph(raw.split('\r\n\r\n')[1])
    if (id === 'title') confirm()
    if (id === 'open') equal(firstParagraph(preview), '<p>甲🌏e\u0301 </p>\n')
    else if (id !== 'partial-definition') equal(firstParagraph(preview) + second, frame.html)
    if (frame === stop) break
  }

  raw += decoder.decode()
  equal(raw, stop.md)
  preview.advance(first, true)
  if (stop.id === 'partial-definition') confirm()
  const expected = utf8.encode(stop.html)
  deepEqual(utf8.encode(firstParagraph(preview) + second), expected)
  deepEqual(blunt.convertBytes(Buffer.concat(wire)), expected)
})

test('a late definition revises the reference and preserves the original autolink', t => {
  const index = new Revisions()
  t.after(() => index.free())
  const reader = 'x `<u>` <https://a`> [题][id] 后'
  const prefix = '<p>x <code>&lt;u&gt;</code> <a href="https://a%60">https://a`</a> '
  const literal = prefix + '[题][id] 后</p>\n'
  const resolved = prefix + '<a href="/doc" title="标🌏">题</a> 后</p>\n'
  equal(index.paragraph(reader), literal)
  deepEqual(blunt.convert(reader), utf8.encode(literal))

  const chunks = track.slice(-2).flatMap(frame => frame.chunks)
  const decoder = new TextDecoder('utf-8', { fatal: true })
  let tail = ''
  for (const chunk of chunks) tail += decoder.decode(chunk, { stream: true })
  tail += decoder.decode()
  equal(index.define(tail.trim()), true)
  const revisions = []
  readRevisions(index.flush(1), (id, html) => revisions.push([id, html]))
  deepEqual(revisions, [[0, resolved]])
  equal(index.pending(), 0)
  deepEqual(blunt.convertBytes(Buffer.concat([utf8.encode(reader), ...chunks])), utf8.encode(resolved))
})

test('successful preview does not imply a valid final document', t => {
  const source = '[x](z:z)'
  const preview = new StrongPreview(source.length, segmenter)
  t.after(() => preview.dispose())
  preview.advance(source, true)
  equal(preview.characters.join(''), source)
  throws(() => blunt.convertBytes(utf8.encode(source)),
    error => String(error) === '链接或图片地址超出支持范围')
})
