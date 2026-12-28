import { equal, throws } from "node:assert/strict"
import { readFileSync } from "node:fs"
import { initSync, MarkerIndex } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })

function check(index, bytes, width) {
  let escaped = false
  let count = 0
  equal(index.prefix(0), 0)
  for (const [i, value] of bytes.entries()) {
    if (escaped) escaped = false
    else if (value === 92) escaped = true
    else if (value === 42 || value === 96) count++
    if ((i + 1) % width === 0 || i + 1 === bytes.length) {
      equal(index.prefix(Math.ceil((i + 1) / width)), 2 * count + Number(escaped))
    }
  }
}

for (const width of [1, 7, 64, 1024]) {
  const bytes = new TextEncoder().encode("🙂 \\* 正文 **字** `代码` \\\\\r\n".repeat(133))
  const index = new MarkerIndex(bytes, width)
  const pieces = Math.ceil(bytes.length / width)
  check(index, bytes, width)
  for (let i = 0; i < 64; i++) {
    const piece = (i * 101) % pieces
    const part = bytes.subarray(piece * width, (piece + 1) * width)
    part.fill([42, 92, 96, 32][i % 4])
    index.replace(piece, part)
    check(index, bytes, width)
  }
  throws(() => index.replace(pieces, bytes))
  throws(() => index.prefix(pieces + 1))
  index.free()
}
console.log("Wasm marker counts and escape states matched after edits")
