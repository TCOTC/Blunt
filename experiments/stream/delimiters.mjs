import { deepStrictEqual, equal } from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import MarkdownIt from "markdown-it"
import cjkFriendly from "markdown-it-cjk-friendly"
import { initSync, render } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })
const cmark = fileURLToPath(new URL("../../.tmp/cmark-build/src/cmark" + (process.platform === "win32" ? ".exe" : ""), import.meta.url))
const md = new MarkdownIt("commonmark")
const friendly = new MarkdownIt("commonmark").use(cjkFriendly)
const inputs = new Set()
const trials = []
for (const lead of ["", "前", "A", "。"]) {
  for (const text of ["文", "文，", "文!", "文”", "“文”", "（文）", "文🙂", "文𠮷", "a", "a!"]) {
    for (let extra = 0; extra <= 12; extra++) {
      for (const next of ["字", "A", "𠮷", "!", "，", "”", "🙂", " ", "\n"]) {
        const pair = lead + "**" + text + "**"
        const first = pair + (extra ? "*" : next)
        const run = pair + "*".repeat(extra) + next
        for (const tail of ["尾", "尾**", "尾*字*"]) {
          const full = run + tail
          for (const source of [pair, first, run, full]) inputs.add(source)
          trials.push({ text, pair, first, run, full })
        }
      }
    }
  }
}
for (const s of ["**文***字**", "**文****字**", "**文，**字", "**文**字", "**文****字"]) inputs.add(s)
const longRuns = [4, 7, 13, 100, 301, 3073].map(length => "**文" + "*".repeat(length))
for (const run of longRuns) {
  inputs.add(run + "字")
  inputs.add(run + " 字")
}
const sources = [...inputs]
const native = execFileSync(cmark, [], {
  input: sources.join("\n\n---\n\n"),
  encoding: "utf8",
  maxBuffer: 8 * 1024 * 1024,
}).replaceAll("\r\n", "\n").trimEnd().split("\n<hr />\n")
equal(native.length, sources.length)
const engines = new Map([
  ["cmark", native],
  ["markdown-it", sources.map(s => md.render(s).trimEnd())],
  ["cjk", sources.map(s => friendly.render(s).trimEnd())],
  ["markdown-rs", sources.map(s => render(s).trimEnd())],
].map(([name, outputs]) => [name, new Map(sources.map((s, i) => [s, outputs[i]]))]))

const summary = ["engine,trials,final_strong,lost_pair,lost_first,lost_run"]
for (const [name, outputs] of engines) {
  const lost = [0, 0, 0]
  let final = 0
  for (const { text, pair, first, run, full } of trials) {
    const has = s => outputs.get(s).includes("<strong>" + text + "</strong>")
    if (has(full)) {
      final++
    } else {
      for (const [i, source] of [pair, first, run].entries()) if (has(source)) lost[i]++
    }
  }
  equal(outputs.get("**文**字"), "<p><strong>文</strong>字</p>")
  equal(outputs.get("**文，**字"), name === "cjk" ? "<p><strong>文，</strong>字</p>" : "<p>**文，**字</p>")
  equal(outputs.get("**文****字"), "<p>**文****字</p>")
  for (const run of longRuns) {
    equal(outputs.get(run + "字").includes("<strong>文</strong>"), false, name + run.length)
    equal(outputs.get(run + " 字").includes("<strong>文</strong>"), true, name + run.length)
  }
  equal(lost[2], 0)
  summary.push([name, trials.length, final, ...lost].join(","))
}
for (const s of ["**文***字**", "**文****字**"]) {
  summary.push(JSON.stringify([s, ...Array.from(engines.values(), results => results.get(s))]))
}
const actual = summary.join("\n")
if (process.argv.includes("--verify")) {
  deepStrictEqual(actual, readFileSync(new URL("delimiters.txt", import.meta.url), "utf8").replaceAll("\r\n", "\n").trimEnd())
} else {
  console.log(actual)
}
