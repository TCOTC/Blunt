import { deepStrictEqual, equal } from "node:assert/strict"
import { readFileSync } from "node:fs"
import { initSync, InlineSession } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })
const encoder = new TextEncoder()

function run(parts, direct, trace) {
  const start = process.hrtime.bigint()
  const session = new InlineSession(true)
  const decoder = direct ? null : new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })
  let end = 0
  for (const part of parts) {
    if (direct) end = session.push_bytes(part)
    else {
      const text = decoder.decode(part, { stream: true })
      if (text) end = session.push(text)
    }
    trace?.push(end)
  }
  if (decoder) {
    const tail = decoder.decode()
    if (tail) end = session.push(tail)
  }
  const events = session.finish()
  return { ns: Number(process.hrtime.bigint() - start), events, end }
}

console.log("sample,chunk,bytes,round,direct_ns,text_ns")
for (const [name, source] of [
  ["mixed", "前 **重点🙂** `代码` \\* 后文 ".repeat(512)],
  ["ascii", "text **bold** `code` \\* tail ".repeat(512)],
]) {
  const bytes = encoder.encode(source)
  for (const size of [1, 16, 128, 4096]) {
    const parts = []
    for (let i = 0; i < bytes.length; i += size) parts.push(bytes.subarray(i, i + size))
    const a = []
    const b = []
    const expected = run(parts, false, a)
    deepStrictEqual(run(parts, true, b).events, expected.events)
    deepStrictEqual(a, b)
    for (let round = 0; round < 36; round++) {
      const times = []
      for (const direct of round % 2 ? [true,false] : [false,true]) {
        const result = run(parts, direct)
        equal(result.end, expected.end)
        deepStrictEqual(result.events, expected.events)
        times[Number(direct)] = result.ns
      }
      if (round >= 6) console.log([name, size, bytes.length, round, times[1], times[0]].join(","))
    }
  }
}
