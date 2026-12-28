import { Emphasis } from "./target/web/blunt_web_check.js"

export function expand(events, marks) {
  if (!events) return
  for (let i = 0; i < events.length; i += 3) {
    const open = events[i]
    let close = events[i + 1]
    let left = events[i + 2]
    while (left) {
      const width = Math.min(left, 2)
      left -= width
      marks.push(open + left, close, width)
      close += width
    }
  }
}

export function trace(parts, grouped) {
  const parser = new Emphasis(grouped)
  const marks = []
  const boundaries = []
  let stable = 0
  function collect(events) {
    if (!events) return
    const start = marks.length
    if (grouped) expand(events, marks)
    else for (const item of events) marks.push(item)
    for (let i = start; i < marks.length; i += 3) {
      if (marks[i] < stable) throw new Error("改写了已发布的标记")
    }
  }
  for (const part of parts) {
    collect(parser.push(part))
    const end = parser.stable_end()
    if (end < stable) throw new Error("发布边界后退")
    stable = end
    boundaries.push(end, marks.length / 3)
  }
  collect(parser.finish())
  return { boundaries, marks }
}

export function verifyPairs() {
  const cases = [
    ["**文，**字", [0,8,2]],
    ["*****字*****", [3,8,2,1,10,2,0,12,1]],
    ["**文****字", []],
    ["*a **文** b*", [3,8,2,0,12,1]],
    ["**🙂**字", [0,6,2]],
    ["**未完", []],
  ]
  for (const [source, expected] of cases) {
    const chars = Array.from(source)
    for (let i = 0; i <= chars.length; i++) {
      const parts = [chars.slice(0,i).join(""),chars.slice(i).join("")]
      const base = trace(parts,false)
      const grouped = trace(parts,true)
      if (String(base.marks) !== String(expected) || String(grouped.marks) !== String(expected) ||
          String(base.boundaries) !== String(grouped.boundaries)) throw new Error("星号配对异常 " + source)
    }
  }
  return "嵌套强调、中文标点与合并事件通过。"
}
