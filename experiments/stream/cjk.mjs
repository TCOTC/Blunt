import { equal, deepStrictEqual, throws } from "node:assert/strict"
import { readFileSync } from "node:fs"
import MarkdownIt from "markdown-it"
import cjkFriendly from "markdown-it-cjk-friendly"
import { loadTable, useTable } from "./classes.mjs"

const plain = new MarkdownIt("commonmark")
const cjk = new MarkdownIt("commonmark").use(cjkFriendly)
const table = new MarkdownIt("commonmark")
const binary = readFileSync(new URL("./target/cjk.bin", import.meta.url))
throws(() => loadTable(binary.subarray(0, -1)), /字符表长度不符/)
throws(() => loadTable(binary.subarray(1)), /字符表格式不符/)
const data = loadTable(binary)
useTable(table, data)

if (process.argv.includes("--unicode")) {
  const states = [cjk, table].map(md => new md.inline.State("",md,{},[]))
  let count = 0
  function check(source, pos, split) {
    const [ref, test] = states
    ref.src = test.src = source
    ref.posMax = test.posMax = source.length
    const a = ref.scanDelims(pos, split)
    const b = test.scanDelims(pos, split)
    if (a.length !== b.length || a.can_open !== b.can_open || a.can_close !== b.can_close) {
      deepStrictEqual(b, a, JSON.stringify(source))
    }
    count++
  }
  for (let code = 0; code <= 0x10ffff; code++) {
    if (code >= 0xd800 && code <= 0xdfff) continue
    const c = String.fromCodePoint(code)
    check(c + "**a", c.length, true)
    check("a**" + c, 1, true)
    check(c + "**!", c.length, true)
    check("!**" + c, 1, true)
    check(c + "_a", c.length, false)
    check("a_" + c, 1, false)
    check(c + "\ufe01**a", c.length + 1, true)
  }
  console.log(count + " scalar contexts matched")
}
const selective = new MarkdownIt("commonmark")
const fallback = cjk.inline.State.prototype.scanDelims
selective.inline.State = class extends selective.inline.State {
  scanDelims(start, canSplitWord) {
    const left = this.src.charCodeAt(start - 1)
    if (left >= 0xfe00 && left <= 0xfe0e) return fallback.call(this, start, canSplitWord)
    const result = super.scanDelims(start, canSplitWord)
    const right = this.src.charCodeAt(start + result.length)
    if ((left < 128 && right < 128) || start === 0 || start + result.length === this.posMax ||
        (result.can_open && result.can_close) || left === 32 || right === 32) return result
    return fallback.call(this, start, canSplitWord)
  }
}

function cases(name) {
  return readFileSync(new URL("../../.tmp/markdown-cjk-friendly/testcases/" + name, import.meta.url), "utf8").replaceAll("\r\n", "\n")
}

const neighbors = ["", " ", "\n", "x", "!", "9", "中", "𠮷", "，", "。", "”", "中\u{E0100}", "”\ufe01", "!\ufe0e", "a\ufe00", "字\ufe0f", "🙂", "ﾊ", "한", "あ", "㊗", "\u3000"]
const mixed = []
for (const left of neighbors) for (const right of neighbors) {
  for (const marker of ["*", "**", "***", "_", "__"]) {
    const source = left + marker + right
    const scan = md => new md.inline.State(source,md,{},[]).scanDelims(left.length, marker[0] === "*")
    deepStrictEqual(scan(selective),scan(cjk),source)
    deepStrictEqual(scan(table),scan(cjk),source)
    mixed.push("前" + left + marker + right + "文" + marker + "后")
  }
}

const summary = ["sample,inputs,changed_by_cjk"]
function verify(name, samples) {
  let changed = 0
  for (const sample of samples) {
    const html = cjk.render(sample)
    equal(selective.render(sample),html,sample)
    equal(table.render(sample),html,sample)
    if (plain.render(sample) !== html) changed++
  }
  summary.push([name,samples.length,changed].join(","))
}
verify("commonmark",JSON.parse(cases("commonmark.json")).map(test => test.markdown))
for (const name of ["strong","korean","pseudo-emoji","non-bmp","underscore-cjk-punct"]) {
  verify(name,cases(name + ".md").trim().split(/\n{2,}/))
}
verify("neighbors",mixed)

function benchmark() {
  const rows = ["sample,round,scans,plain_us,cjk_us,selective_us,table_us"]
  const parsers = [plain,cjk,selective,table]
  for (const [name, pattern] of [
    ["ascii","a**b**c, **d**. "], ["han","我**喜欢**这里，读**正文**。"],
    ["punct","前**（内容）**后，前**内容。**后"], ["emoji","前**🙂**后，**𠮷**文"],
  ]) {
    const source = pattern.repeat(64)
    const positions = Array.from(source.matchAll(/\*+/g), m => m.index)
    const states = parsers.map(md => new md.inline.State(source,md,{},[]))
    const repeats = 256
    for (let round = 0; round < 16; round++) {
      const times = []
      const sums = []
      for (let n = 0; n < states.length; n++) {
        const index = (round + n) % states.length
        const state = states[index]
        let sum = 0
        const start = performance.now()
        for (let k = 0; k < repeats; k++) {
          for (const pos of positions) {
            const result = state.scanDelims(pos, true)
            sum += result.length + Number(result.can_open) + Number(result.can_close)
          }
        }
        times[index] = Math.round((performance.now() - start) * 1000)
        sums[index] = sum
      }
      equal(sums[1],sums[2])
      equal(sums[1],sums[3])
      if (round >= 4) rows.push([name,round,positions.length * repeats,...times].join(","))
    }
  }
  return rows.join("\n")
}

function renderBenchmark() {
  const rows = ["sample,round,bytes,repeats,cjk_us,table_us"]
  const engines = [cjk, table]
  const repeats = 16
  for (const [name, pattern] of [
    ["sparse","这里有一段普通正文，用来观察标记较少时的性能。".repeat(10) + "还有**一处强调**。"],
    ["punct","请先读**（正文）**再看**结论。**下一段。".repeat(10)],
    ["mixed","中文**备注。**见[链接](page)，再读 `code` 和 *English*。\n\n".repeat(5)],
  ]) {
    const source = pattern.repeat(32)
    const expected = cjk.render(source)
    equal(table.render(source),expected)
    for (let round = 0; round < 16; round++) {
      const times = []
      for (const index of [round % 2, 1 - round % 2]) {
        const engine = engines[index]
        let length = 0
        const start = performance.now()
        for (let k = 0; k < repeats; k++) length += engine.render(source).length
        times[index] = Math.round((performance.now() - start) * 1000)
        equal(length, expected.length * repeats)
      }
      if (round >= 4) rows.push([name,round,Buffer.byteLength(source),repeats,...times].join(","))
    }
  }
  return rows.join("\n")
}

if (process.argv.includes("--render")) console.log(renderBenchmark())
else if (process.argv.includes("--bench")) console.log(benchmark())
else if (process.argv.includes("--verify")) equal(summary.join("\n"), readFileSync(new URL("cjk.csv",import.meta.url),"utf8").replaceAll("\r\n","\n").trimEnd())
else console.log(summary.join("\n"))
