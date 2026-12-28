import { readFileSync, writeFileSync } from "node:fs"
import { eastAsianWidthType } from "get-east-asian-width"
import MarkdownIt from "markdown-it"
import { SPACE, PUNCT, CJK, IDEOGRAPHIC_SELECTOR, SEPARATOR, QUOTE } from "./classes.mjs"

function flags(code, utils) {
  const char = String.fromCodePoint(code)
  let bits = utils.isWhiteSpace(code) ? SPACE : 0
  if (utils.isMdAsciiPunct(code) || utils.isPunctChar(char)) bits |= PUNCT
  if (/^\p{Zs}$/u.test(char)) bits |= SEPARATOR
  if (code < 0x1100) return bits
  const width = eastAsianWidthType(code)
  if (width === "fullwidth" || width === "halfwidth" ||
      (width === "wide" && !/\p{Emoji_Presentation}/u.test(char)) ||
      (width === "neutral" && /\p{sc=Hangul}/u.test(char))) bits |= CJK
  if (width === "ambiguous") {
    if (code >= 0xe0100 && code <= 0xe01ef) bits |= IDEOGRAPHIC_SELECTOR
    if ("‘’“”".includes(char)) bits |= QUOTE
  }
  return bits
}

function buildTable(utils, shift) {
  const size = 1 << shift
  const pages = new Uint16Array(0x110000 / size)
  const unique = new Map()
  const blocks = []
  for (let i = 0; i < pages.length; i++) {
    const block = new Uint8Array(size)
    for (let j = 0; j < size; j++) block[j] = flags(i * size + j, utils)
    const key = String.fromCharCode(...block)
    if (!unique.has(key)) {
      unique.set(key, blocks.length)
      blocks.push(block)
    }
    pages[i] = unique.get(key)
  }
  const bytes = new Uint8Array(blocks.length * size)
  blocks.forEach((block, i) => bytes.set(block, i * size))
  return { pages: blocks.length <= 256 ? Uint8Array.from(pages) : pages, bytes, shift }
}

const { utils } = new MarkdownIt()
if (process.argv.includes("--sizes")) {
  console.log("page,indices,blocks")
  for (const shift of [5,6,7,8,9,10]) {
    const { pages, bytes } = buildTable(utils, shift)
    console.log([1 << shift, pages.byteLength, bytes.byteLength].join(","))
  }
} else {
  const samples = process.argv.includes("--bench") ? 8 : 1
  console.log("round,gen_us,bytes")
  for (let i = 0; i < samples; i++) {
    const start = performance.now()
    const { pages, bytes, shift } = buildTable(utils, 6)
    const time = Math.round((performance.now() - start) * 1000)
    console.log([i, time, pages.byteLength + bytes.byteLength].join(","))
    if (i === samples - 1) {
      if (pages.BYTES_PER_ELEMENT !== 1) throw new Error("需要扩展页索引格式")
      const output = Buffer.concat([Buffer.from([1,shift,1]), pages, bytes])
      const path = new URL("./cjk.bin", import.meta.url)
      if (process.argv.includes("--write")) writeFileSync(path, output)
      else if (!output.equals(readFileSync(path))) throw new Error("分类表与当前生成环境不一致")
    }
  }
}
