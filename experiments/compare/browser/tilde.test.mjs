import { equal } from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { firstDifference, loadBlunt } from './bridge.mjs'
import { frames } from './traces/replay.mjs'

const blunt = await loadBlunt(readFileSync(new URL('./target/web/blunt_bg.wasm', import.meta.url)))
const utf8 = new TextEncoder()
const tail = ' ~a\\~~b'
const deleted = ' <del>a~</del>b</p>\n'
const link = '<p><a href="/">~</a>' + deleted
const image = '<p><img src="/" alt="~" />' + deleted
const angle = '```\n<\n```'
const code = '<pre><code>&lt;\n</code></pre>\n'

function check(md, html) {
  const expected = utf8.encode(html)
  equal(firstDifference(blunt.convert(md), expected), null, 'string ' + md)
  equal(firstDifference(blunt.convertBytes(utf8.encode(md)), expected), null, 'bytes ' + md)
}

test('code does not interrupt the outer strikethrough', () => {
  check('~<code>~~+~~</code>~', '<p><del><code>~~+~~</code></del></p>\n')
})

test('a fenced angle cannot change an escaped tilde in an earlier paragraph', () => {
  const direct = '[~](/)' + tail
  check(direct, link)
  check(direct + '\n\n' + angle, link + code)
  check('[d]: /\n\n' + direct + '\n\n' + angle, link + code)
  check(angle + '\n\n' + direct + '\n\n' + angle, code + link + code)
  check('![~][d]' + tail + '\n\n' + angle + '\n\n[d]: /', image + code)
})

test('editing only the later fence keeps the resolved paragraph intact', () => {
  const name = 'escaped-tilde'
  const head = '🌏\r\n\r\n[d]: /\r\n\r\n[~][d]' + tail + '\r\n\r\n```\r\n'
  const html = '<p>🌏</p>\n' + link
  const original = html + '<pre><code>x\n</code></pre>\n'
  const at = utf8.encode(head).length
  const end = head.length
  const edit = (id, remove, insert, expected) => ({
    id, remove, insert, utf8: [at, at + 1], utf16: [end, end + 1],
    caret: [at + 1, end + 1], eof: [[1, expected]],
  })
  const trace = {
    name, initial: [[1, head + 'x\r\n```']], eof: [[1, original]],
    steps: [edit('insert-angle', 'x', '<', html + code), edit('restore', '<', 'x', original)],
  }
  for (const frame of frames({ cases: [trace], sameEnd: [name] })) check(frame.md, frame.html)
})

test('later HTML preserves crossing candidates and entire delimiter runs', () => {
  check('*~a*b~ <u>~</u>', '<p><em>~a</em>b~ <u>~</u></p>\n')
  check('*a****b**c <u>~</u>', '<p><em>a</em>***b**c <u>~</u></p>\n')
  check('[d]: /\n\n**[~](/)a***b**c\n\n' + angle,
    '<p><strong><a href="/">~</a>a</strong><em>b</em>*c</p>\n' + code)
})
