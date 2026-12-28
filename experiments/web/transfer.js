import init, { Session } from "./target/web/blunt_web_check.js"

await init()

function verify(parts) {
  const base = new Session()
  const sparse = new Session()
  let empty = 0
  for (const chunk of parts) {
    const expected = base.push(chunk)
    const actual = sparse.push_sparse(chunk)
    if (base.stable_end() !== sparse.stable_end()) throw new Error("边界不一致")
    if (!expected.length) {
      if (actual != null) throw new Error("空事件返回了数组")
      empty++
    } else if (expected.length !== actual?.length || expected.some((v, i) => v !== actual[i])) {
      throw new Error("事件不一致")
    }
  }
  if (String(base.finish()) !== String(sparse.finish())) throw new Error("定稿不一致")
  return empty
}

function run(parts, sparse, repeats) {
  let checksum = 0
  const start = performance.now()
  for (let n = 0; n < repeats; n++) {
    const session = new Session()
    for (const part of parts) {
      const events = sparse ? session.push_sparse(part) : session.push(part)
      checksum += session.stable_end() + (events?.length ?? 0)
    }
    checksum += session.finish().length
  }
  return [Math.round((performance.now() - start) * 1000), checksum]
}

export function transfer() {
  const rows = ["sample,step,parts,empty,repeats,round,array_us,sparse_us"]
  for (const [name, pattern] of [["plain", "这是普通文本示例"], ["mixed", "前**中**后。"], ["dense", "**粗体**"]]) {
    const source = pattern.repeat(2048)
    for (const step of [1, 32]) {
      const parts = []
      for (let i = 0; i < source.length; i += step) parts.push(source.slice(i, i + step))
      const empty = verify(parts)
      const repeats = step === 1 ? 3 : 16
      for (let i = 0; i < 16; i++) {
        const first = run(parts, i % 2 === 1, repeats)
        const second = run(parts, i % 2 === 0, repeats)
        if (first[1] !== second[1]) throw new Error("校验值不一致")
        const [base, sparse] = i % 2 === 1 ? [second, first] : [first, second]
        if (i >= 4) rows.push([name, step, parts.length, empty, repeats, i, base[0], sparse[0]].join(","))
      }
    }
  }
  return rows.join("\n")
}
