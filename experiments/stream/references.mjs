import { equal } from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import MarkdownIt from "markdown-it"
import { initSync, render } from "../web/target/web/blunt_web_check.js"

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
}
console.log("Cross-paragraph link and emphasis cases matched")
