import { deepStrictEqual, equal, throws } from "node:assert/strict"
import { readFileSync } from "node:fs"
import { initSync, InlineSession } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })
const { checkStream } = await import("../web/stream.js")
console.log(checkStream())
const encoder = new TextEncoder()
for (const text of ["", "见**重点🙂**后文", "```𠮷``文``", "前\\*🙂`**x**`后", "e\u0301*文，*字", "\uFEFF**🙂**"]) {
  const bytes = encoder.encode(text)
  const trace = new InlineSession(true)
  const ends = [0]
  for (const char of text) {
    for (let n = 1; n < encoder.encode(char).length; n++) ends.push(ends.at(-1))
    ends.push(trace.push(char))
  }
  const events = trace.finish()
  for (let cut = 0; cut <= bytes.length; cut++) {
    const parser = new InlineSession(true)
    equal(parser.push_bytes(bytes.subarray(0, cut)), ends[cut])
    equal(parser.push_bytes(new Uint8Array()), ends[cut])
    equal(parser.push_bytes(bytes.subarray(cut)), ends.at(-1))
    deepStrictEqual(parser.finish(), events)
    const cancelled = new InlineSession(true)
    cancelled.push_bytes(bytes.subarray(0, cut))
    cancelled.free()
    throws(() => cancelled.push("x"))
  }
  const parser = new InlineSession(true)
  for (let i = 0; i < bytes.length; i++) equal(parser.push_bytes(bytes.subarray(i, i + 1)), ends[i + 1])
  deepStrictEqual(parser.finish(), events)
}

const smile = encoder.encode("🙂")
for (let n = 1; n < smile.length; n++) {
  const parser = new InlineSession(true)
  equal(parser.push_bytes(smile.subarray(0, n)), 0)
  throws(() => parser.push("x"), /补全/)
  throws(() => parser.push_bytes(Uint8Array.of(0x41)), /无效/)
  equal(parser.push_bytes(smile.subarray(n)), 4)
  equal(parser.push("a"), 5)
  equal(parser.finish().length, 0)
  const truncated = new InlineSession(true)
  truncated.push_bytes(smile.subarray(0, n))
  throws(() => truncated.finish(), /不完整/)
}
for (const invalid of [[0x80],[0xc0,0x80],[0xed,0xa0,0x80],[0xff],[0xf4,0x90,0x80,0x80]]) {
  const parser = new InlineSession(true)
  throws(() => parser.push_bytes(Uint8Array.of(42, 97, 42, 32, ...invalid)), /无效/)
  equal(parser.take_events(), undefined)
  equal(parser.push("x"), 1)
  parser.free()
}
console.log("UTF-8 splits, resume, malformed input and cancellation matched")
