import { deepStrictEqual, equal } from "node:assert/strict"
import { readFileSync } from "node:fs"
import { TreeFragment, type Input, type Tree } from "@lezer/common"
import { parser } from "@lezer/markdown"
import remend from "remend"
import * as smd from "streaming-markdown"

type Volume = { chunk: number; read: number }

function countInput(source: string, volume: Volume): Input {
  return {
    length: source.length,
    lineChunks: true,
    chunk(from) {
      const end = source.indexOf("\n", from)
      const text = source.slice(from, end === -1 ? source.length : end === from ? from + 1 : end)
      volume.chunk += text.length
      return text
    },
    read(from, to) {
      const text = source.slice(from, to)
      volume.read += text.length
      return text
    },
  }
}

function nodes(tree: Tree) {
  const result: number[] = []
  tree.iterate({
    enter(node) {
      result.push(node.type.id, node.from, node.to)
    },
    leave() {
      result.push(-1)
    },
  })
  return result
}

function measure(source: string, step: number) {
  const fresh = { chunk: 0, read: 0 }
  const reuse = { chunk: 0, read: 0 }
  let fragments: readonly TreeFragment[] = []
  for (let start = 0; start < source.length; start += step) {
    const prefix = source.slice(0, start + step)
    const changed = TreeFragment.applyChanges(fragments, [
      { fromA: start, toA: start, fromB: start, toB: prefix.length },
    ])
    const baseline = parser.parse(countInput(prefix, fresh))
    const updated = parser.parse(countInput(prefix, reuse), changed)
    deepStrictEqual(nodes(updated), nodes(baseline), "Tree mismatch at " + prefix.length)
    fragments = TreeFragment.addTree(updated)
  }
  return [fresh.chunk, fresh.read, reuse.chunk, reuse.read]
}

type Event = ["open", number] | ["end"] | ["text", string] | ["attr", number, string]

function trace(chunks: string[], finish = true) {
  const events: Event[] = []
  const renderer: smd.Renderer<Event[]> = {
    data: events,
    add_token(log, type) {
      log.push(["open", type])
    },
    end_token(log) {
      log.push(["end"])
    },
    add_text(log, text) {
      const last = log.at(-1)
      if (last?.[0] === "text") last[1] += text
      else if (text) log.push(["text", text])
    },
    set_attr(log, type, value) {
      log.push(["attr", type, value])
    },
  }
  const state = smd.parser(renderer)
  for (const chunk of chunks) smd.parser_write(state, chunk)
  if (finish) smd.parser_end(state)
  return events
}

const links = {
  inline: "见[文档](doc.md)。",
  late: "见[文档][id]。\n\n[id]: doc.md",
}
const definitions = ["见[文档][1]。", "见[1][]。", "见[1]。"].flatMap(text => [
  text + "\n\n[1]: doc.md",
  "[1]: doc.md\n\n" + text,
])

const incomplete = "这里是**重点"
equal(remend(incomplete), incomplete + "**")
deepStrictEqual(trace([incomplete], false), [
  ["open", smd.PARAGRAPH], ["text", "这里是"], ["open", smd.STRONG_AST], ["text", "重"],
])
deepStrictEqual(trace([incomplete]), [
  ["open", smd.PARAGRAPH], ["text", "这里是"], ["open", smd.STRONG_AST], ["text", "重点"],
])

for (const sample of [...Object.values(links), ...definitions, "中文**加粗**🌏", "```ts\nconst x = 1\n```", "名称 | 结果\n--- | ---"]) {
  const whole = trace([sample])
  const chars = [...sample]
  deepStrictEqual(trace(chars), whole, sample)
  for (let i = 1; i < chars.length; i++) {
    deepStrictEqual(trace([chars.slice(0, i).join(""), chars.slice(i).join("")]), whole, sample)
  }
}
function hrefCount(text: string) {
  return trace([text]).filter(e => e[0] === "attr" && e[1] === smd.HREF && e[2] === "doc.md").length
}
equal(hrefCount(links.inline), 1)
console.error("streaming-markdown: split traces match; inline / late href counts:", hrefCount(links.inline), hrefCount(links.late))

const patterns = {
  paragraph: ["", "abcdefgh"],
  softBreaks: ["", "abcdefg\n"],
  paragraphs: ["", "abcdef\n\n"],
  fence: ["```text\n", "abcdefg\n"],
  fenceBlanks: ["```text\n", "abcdef\n\n"],
}
const rows = ["sample,length,step,fresh_chunk,fresh_read,reuse_chunk,reuse_read"]
for (const [name, [header, pattern]] of Object.entries(patterns)) {
  for (const length of [4096, 8192, 16384]) {
    const source = (header + pattern.repeat(Math.ceil(length / pattern.length))).slice(0, length)
    for (const step of [63, 64, 256]) {
      rows.push([name, source.length, step, ...measure(source, step)].join(","))
    }
  }
}

const csv = rows.join("\n")
if (process.argv.includes("--verify")) {
  const expected = readFileSync(new URL("reads.csv", import.meta.url), "utf8")
  equal(csv, expected.replaceAll("\r\n", "\n").trimEnd())
  equal(hrefCount(links.late), 0)
  for (const sample of definitions) equal(hrefCount(sample), 0, sample)
  console.log("Recorded observations reproduced")
} else {
  console.log(csv)
}
