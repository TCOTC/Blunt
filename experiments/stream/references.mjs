import { deepStrictEqual, equal } from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import MarkdownIt from "markdown-it"
import { initSync, render, Session } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })
const md = new MarkdownIt("commonmark")
const cmark = fileURLToPath(new URL("../../.tmp/cmark-build/src/cmark" + (process.platform === "win32" ? ".exe" : ""), import.meta.url))
const target = '<a href="/a">文</a>'
const cases = [
  ["见[1]。", "见[1]。", '见<a href="/a">1</a>。'],
  ["见[文][1]", "见[文][1]", "见" + target],
  ["见[文][]", "见[文][]", "见" + target],
  ["见[文]", "见[文]", "见" + target],
  ["前 **文字 [链接**][1]。", "前 <strong>文字 [链接</strong>][1]。", '前 **文字 <a href="/a">链接**</a>。'],
  ["前 [a [b][1]](/outer)", '前 <a href="/outer">a [b][1]</a>', '前 [a <a href="/a">b</a>](/outer)'],
  ["见[1](/direct)", '见<a href="/direct">1</a>'],
  ["见`[1]`", "见<code>[1]</code>"],
  ["见\\[1]", "见[1]"],
]
const definitions = "[1]: /a\n[文]: /a"
const later = "[1]: /b\n[文]: /b"
const gap = "普通段落。\n\n".repeat(128)
function check(source, expected) {
  const reference = "<p>" + expected + "</p>"
  const native = execFileSync(cmark, { input: source, encoding: "utf8" })
  for (const html of [native, render(source), md.render(source)]) {
    equal(html.split(/\r?\n/, 1)[0], reference, source.slice(0, 60))
  }
}

for (const [text, initial, linked = initial] of cases) {
  const prefix = text + "\n\n" + gap
  check(prefix, initial)
  check(prefix + definitions, linked)
  check(definitions + "\n\n" + prefix + later, linked)

  const session = new Session()
  const env = {}
  const row = Buffer.from(text)
  const revised = new Set()
  let view = md.renderInline(text, env)
  let size = 0
  for (const char of prefix) {
    size += Buffer.byteLength(char)
    const events = session.push(char)
    for (let i = 0; i < events.length; i += 3) equal(events[i], 1)
    if (!text.includes("*")) equal(session.display_end(), size)
  }
  equal(session.display_end(), size)
  equal(view, initial)
  const input = Buffer.from(prefix + definitions)
  function update(events) {
    const before = revised.size
    for (let i = 0; i < events.length;) {
      const kind = events[i++]
      const start = events[i++]
      const end = events[i++]
      if (kind === 6) {
        md.parse(input.toString("utf8", start, end), env)
      } else {
        equal(kind, 3)
        const stop = events[i++]
        const urlStart = events[i++]
        const urlEnd = events[i++]
        equal(input.toString("utf8", urlStart, urlEnd), "/a")
        equal(start > 0 && end < stop && stop <= row.length, true)
        revised.add(input.toString("utf8", start - 1, stop))
      }
    }
    if (revised.size > before) view = md.renderInline(text, env)
  }
  for (const char of "[1]: /a") deepStrictEqual([...session.push(char)], [])
  equal(view, initial)
  update(session.push("\n"))
  equal(view, text.includes("[1]") ? linked : initial)
  for (const char of "[文]: /a") deepStrictEqual([...session.push(char)], [])
  update(session.finish())
  equal(view, linked)
  equal(revised.size, Number(initial !== linked))
}
console.log("Cross-paragraph link and emphasis cases matched")
