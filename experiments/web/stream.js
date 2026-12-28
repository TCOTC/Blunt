import { Session } from "./target/web/blunt_web_check.js"
import { StrongPreview } from "./preview.js"

function expect(actual, expected) {
  if (actual.length !== expected.length || actual.some((v, i) => v !== expected[i])) {
    throw new Error(`增量事件不符 [${actual}]，预期 [${expected}]`)
  }
}

function parse(parts) {
  const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })
  const session = new Session()
  const events = []
  for (const part of parts) {
    const text = decoder.decode(part, { stream: true })
    events.push(...session.push(text))
  }
  events.push(...session.push(decoder.decode()), ...session.finish())
  return events
}

function checkPreview() {
  const segmenter = new Intl.Segmenter("zh", { granularity: "grapheme" })
  for (const [source, expected, bold] of [
    ["前**重点🌏**后", "前重点🌏后", "重点🌏"],
    ["前**未完", "前**未完", ""],
    ["**", "**", ""],
  ]) {
    const preview = new StrongPreview(source.length, segmenter)
    let raw = ""
    for (const char of source) {
      raw += char
      preview.advance(raw, false)
      const matched = bold && raw.includes("**" + bold + "**")
      const text = matched ? raw.replaceAll("**", "") : raw.split("*")[0]
      if (preview.characters.join("") !== text) throw new Error("预览边界错误 " + raw)
    }
    preview.advance(raw, true)
    preview.advance(raw, true)
    const strong = preview.characters.slice(preview.strongStart, preview.strongEnd).join("")
    if (preview.characters.join("") !== expected || strong !== bold) throw new Error("预览定稿错误")
    preview.dispose()
  }
}

function checkFence() {
  const session = new Session()
  expect(session.push("```\n"), [4, 0, 4])
  expect(session.push("**🌏**\n``"), [])
  expect([session.stable_end()], [13])
  expect(session.push("`\r"), [])
  expect([session.stable_end()], [13])
  expect(session.push("\n后"), [5, 13, 18])
  expect([session.stable_end()], [21])
  expect(session.finish(), [])
}

export function checkStream() {
  const cases = [
    ["前**重要，**后", [1, 5, 14]],
    ["**🌏**", [1, 2, 6]],
    ["**未完", []],
    ["```\r\n**x**\r\n```\r\n**y**", [4, 0, 5, 5, 12, 17, 1, 19, 20]],
    ["```\n🌏", [4, 0, 4, 5, 8, 8]],
    ["[a][x]\n[x]: url", [6, 7, 15, 3, 1, 2, 6, 12, 15]],
    ["[a][x][b][y]\n[x]: u\n[x]: v\n[c][x]", [6, 13, 20, 3, 1, 2, 6, 18, 19, 6, 20, 27, 3, 28, 29, 33, 18, 19]],
  ]
  let count = 0
  for (const [source, expected] of cases) {
    const bytes = new TextEncoder().encode(source)
    for (let i = 0; i <= bytes.length; i++) {
      expect(parse([bytes.subarray(0, i), bytes.subarray(i)]), expected)
      count++
    }
    expect(parse(Array.from(bytes, (_, i) => bytes.subarray(i, i + 1))), expected)
  }
  const session = new Session()
  expect(session.push("[a][x]\n**字*"), [])
  expect([session.stable_end()], [0])
  expect([session.display_end()], [7])
  expect(session.push("*\n[x]: target\n"), [1, 9, 12, 6, 15, 27, 3, 1, 2, 6, 20, 26])
  expect([session.stable_end()], [27])
  expect(session.finish(), [])
  checkFence()
  checkPreview()
  return `增量解析通过，双片切分 ${count} 处，逐字节输入、稳定边界、结束前修订和预览定稿通过。`
}
