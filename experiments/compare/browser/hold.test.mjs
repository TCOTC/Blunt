import { equal, notEqual, ok, throws } from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { firstDifference } from './bridge.mjs'
import { initSync, render, renderBytes } from './target/web/blunt.js'
import { frames } from './traces/replay.mjs'
import { traces } from './traces/traces.mjs'

test('retained HTML bytes survive memory growth, errors and reuse', t => {
  const module = readFileSync(new URL('./target/web/blunt_bg.wasm', import.meta.url))
  const { memory } = initSync({ module })
  const sizes = { initial: memory.buffer.byteLength }
  const utf8 = new TextEncoder()
  const track = [...frames(traces(1))].filter(f => f.name === 'stream-definition')
  const lead = track.find(f => f.id === 'split-unicode').md
  const title = track.find(f => f.id === 'title')
  const close = track.find(f => f.id === 'close')
  const large = lead.repeat(1 << 17)
  const expected = utf8.encode('<p>' + large + '</p>\n' + title.html)
  const text = render(large + '\n\n' + title.md)
  const bytes = renderBytes(utf8.encode(close.md + '\n\n' + large))
  const other = utf8.encode(close.html + '<p>' + large + '</p>\n')
  sizes.retained = memory.buffer.byteLength

  function check(actual, wanted) {
    ok(actual instanceof Uint8Array)
    notEqual(actual.buffer, memory.buffer)
    equal(firstDifference(actual, wanted), null)
  }
  function retained() {
    check(text, expected)
    check(bytes, other)
  }
  retained()
  try {
    memory.grow(1)
    ok(memory.buffer.byteLength > sizes.retained)
  } catch (error) {
    if (!(error instanceof RangeError)) throw error
    t.diagnostic('Explicit growth unavailable. Checking retained bytes across calls only.')
  }
  sizes.afterGrow = memory.buffer.byteLength
  retained()
  throws(() => render('[x](z:z)'), error => String(error) === '链接或图片地址超出支持范围')
  throws(() => renderBytes(Uint8Array.of(97, 0xf0, 0x9f)), error => String(error) === 'invalid UTF-8 at byte 1')
  retained()
  check(renderBytes(utf8.encode(title.md)), utf8.encode(title.html))
  check(render(close.md), utf8.encode(close.html))
  retained()
  sizes.final = memory.buffer.byteLength
  t.diagnostic('Wasm linear memory bytes at checkpoints ' + JSON.stringify(sizes))
})
