import init, { Emphasis } from "./target/web/blunt_web_check.js"
import { expand } from "./pairs.js"

await init()

function prepared(source, grouped) {
  const parser = new Emphasis(grouped)
  if (parser.push(source) || parser.stable_end() !== 0) throw new Error("提前配对")
  return parser
}

function measure(source, grouped, repeats, bytes) {
  const sessions = Array.from({length: repeats}, () => prepared(source, grouped))
  const start = performance.now()
  let size = 0
  for (const parser of sessions) size += parser.finish().byteLength
  const elapsed = Math.round((performance.now() - start) * 1000)
  if (size !== bytes * repeats) throw new Error("输出大小发生变化")
  return elapsed
}

export function burst() {
  const rows = ["sample,marks,flat_bytes,group_bytes,round,repeats,flat_us,group_us"]
  for (const n of [1024,16384,65536]) {
    for (const [sample,source] of [
      ["run","*".repeat(2*n) + "文" + "*".repeat(2*n)],
      ["split","*a ".repeat(n) + "文" + "*".repeat(n)],
    ]) {
      const flat = prepared(source,false).finish()
      const grouped = prepared(source,true).finish()
      const marks = []
      expand(grouped,marks)
      if (flat.length !== 3*n || flat.length !== marks.length || flat.some((v,i) => marks[i] !== v)) {
        throw new Error("配对事件不一致")
      }
      const sizes = [flat.byteLength,grouped.byteLength]
      const repeats = Math.min(128,262144/n)
      for (let i = 0; i < 14; i++) {
        const times = []
        for (const j of [i%2,1-i%2]) times[j] = measure(source,j===1,repeats,sizes[j])
        if (i >= 2) rows.push([sample,n,...sizes,i,repeats,...times].join(","))
      }
    }
  }
  return rows.join("\n")
}

export function storage() {
  const rows = ["sample,marks,stack_bytes"]
  for (const n of [1024,16384,65536]) {
    for (const [sample,source] of [
      ["paired","前**文，**字".repeat(n)],
      ["split","*a ".repeat(n) + "文" + "*".repeat(n)],
      ["run","*".repeat(2*n) + "文" + "*".repeat(2*n)],
      ["mismatch","*a ".repeat(n) + "b**c* ".repeat(n)],
    ]) {
      const session = new Emphasis(false)
      const early = session.push(source)
      const bytes = session.stack_bytes()
      const final = session.finish()
      if (((early?.length ?? 0) + final.length) !== n*3) throw new Error(sample)
      rows.push([sample,n,bytes].join(","))
    }
  }
  return rows.join("\n")
}
