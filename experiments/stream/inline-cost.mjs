import { deepStrictEqual } from "node:assert/strict"
import { readFileSync } from "node:fs"
import { initSync, InlineSession } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })

function run(parts, batch, trace) {
  const parser = new InlineSession(true)
  let stable = 0
  let published = 0
  let reads = 0
  let words = 0
  let largest = 0
  function collect(buffer) {
    if (!buffer) return
    words += buffer.length
    largest = Math.max(largest, buffer.length)
    if (trace) for (const word of buffer) trace.push(word)
  }
  const start = process.hrtime.bigint()
  for (let i = 0; i < parts.length; i++) {
    stable = parser.push(parts[i])
    if (batch === 0 || ((i + 1) % batch === 0 && stable > published)) {
      collect(parser.take_events())
      published = stable
      reads++
    }
  }
  const end = process.hrtime.bigint()
  collect(parser.finish())
  return [reads, words * 4, largest * 4, Number(end - start), Number(process.hrtime.bigint() - end)]
}

console.log("sample,batch,round,parts,reads,bytes,largest_bytes,append_ns,finish_ns")
const mixed = "正文 **粗体** `**代码**` \\* 后续 ".repeat(512)
for (const [name, source] of [
  ["plain", "普通文字和表情 🙂 ".repeat(1024)],
  ["mixed", mixed],
  ["outer", "*" + mixed.trimEnd() + "*."],
  ["pending", "``" + mixed],
]) {
  const parts = Array.from(source)
  const expected = []
  run([source], 1, expected)
  const batches = [0, 1, 8, 32]
  for (const batch of batches) {
    const trace = []
    run(parts, batch, trace)
    deepStrictEqual(trace, expected)
  }
  for (let round = 0; round < 30; round++) {
    for (let i = 0; i < batches.length; i++) {
      const batch = batches[(i + round) % batches.length]
      const result = run(parts, batch)
      if (round >= 6) console.log([name, batch, round, parts.length, ...result].join(","))
    }
  }
}
