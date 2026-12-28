import { deepStrictEqual, equal, rejects } from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import MarkdownIt from "markdown-it"
import { readRevisions, scheduleRevisions } from "../web/revisions.js"
import { initSync, render, Revisions, Session } from "../web/target/web/blunt_web_check.js"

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

function flush(index, rows, limit) {
  const bytes = index.flush(limit)
  const ids = []
  readRevisions(bytes, (id, html) => {
    equal(id < rows.length, true)
    rows[id] = html
    ids.push(id)
  })
  return ids
}

const index = new Revisions()
const paragraphs = [...cases.map(([text]) => text), "见 [ab] [a b] [ a b]。"]
const rows = paragraphs.map(text => index.paragraph(text))
const doc = paragraphs.join("\n\n")
const tail = definitions + "\n[A B]: /space"
equal(rows.join(""), md.render(doc))
for (const def of tail.split("\n")) equal(index.define(def), true)
deepStrictEqual(flush(index, rows, 0), [])
deepStrictEqual(flush(index, rows, 2), [0, 1])
equal(index.define("[ab]: /joined"), true)
const changes = []
while (index.pending()) changes.push(...flush(index, rows, 2))
deepStrictEqual(changes, [2, 3, 4, 5, 9])
const complete = doc + "\n\n" + tail + "\n[ab]: /joined"
equal(rows.join(""), md.render(complete))
equal(rows.join(""), execFileSync(cmark, {input: complete, encoding: "utf8"}).replaceAll("\r\n", "\n"))
index.free()
console.log("Batched Wasm revisions agree with cmark and markdown-it")

async function exercise(mode) {
  const index = new Revisions()
  const controller = new AbortController()
  const pending = []
  const writes = []
  let released = 0
  const release = index.free.bind(index)
  index.free = () => {
    released++
    release()
  }
  for (let i = 0; i < 32; i++) index.paragraph("见 [文][x]。")
  equal(index.define("[x]: /one"), true)
  if (mode === "before") controller.abort()
  const result = scheduleRevisions(index, () => {
    if (mode === "view") controller.abort()
    if (mode === "move" && writes.length) return {start:12, end:14, deferRest:true}
    return {start:28, end:32, deferRest:mode === "move"}
  }, (front, rest) => {
    if (mode === "error") throw new Error("提交失败")
    readRevisions(front, id => writes.push(id))
    if (rest) readRevisions(rest, id => writes.push(id))
    if (mode === "move" && writes.length < 7) equal(rest, null)
    if (mode === "commit") controller.abort()
  }, mode === "limit" ? 0 : 6, controller.signal, run => {
    pending.push(run)
    return () => {}
  })
  if (mode === "queued") controller.abort()
  while (pending.length) {
    pending.shift()()
    if (mode === "between") controller.abort()
  }
  if (mode === "limit") {
    await rejects(result, RangeError)
  } else if (mode === "error") {
    await rejects(result, /提交失败/)
  } else {
    equal(await result, mode === "finish" || mode === "move")
  }
  controller.abort()
  equal(released, 1)
  const ids = [28, 29, 30, 31, ...Array.from({length:28}, (_, i) => i)]
  if (mode === "move") {
    deepStrictEqual(writes, [28, 29, 30, 31, 12, 13, ...ids.slice(4).filter(id => id !== 12 && id !== 13)])
  } else if (mode === "finish") {
    deepStrictEqual(writes, ids)
  } else {
    deepStrictEqual(writes, ["commit", "between"].includes(mode) ? ids.slice(0, 6) : [])
  }
}

for (const mode of ["limit", "before", "queued", "view", "commit", "between", "error", "move", "finish"]) {
  await exercise(mode)
}
console.log("Visible revisions, cancellation and release verified")
