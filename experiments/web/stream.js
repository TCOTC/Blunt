import { Session } from "./target/web/blunt_web_check.js"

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

export function checkStream() {
  const cases = [
    ["前**重要，**后", [1, 5, 14]],
    ["**🌏**", [1, 2, 6]],
    ["**未完", []],
    ["```\r\n**x**\r\n```\r\n**y**", [2, 5, 12, 1, 19, 20]],
    ["[a][x]\n[x]: url", [3, 1, 2, 12, 15]],
    ["[a][x][b][y]\n[x]: u\n[x]: v\n[c][x]", [3, 1, 2, 18, 19, 3, 28, 29, 18, 19]],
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
  expect(session.push("*\n[x]: target\n"), [1, 9, 12, 3, 1, 2, 20, 26])
  expect(session.finish(), [])
  return `增量解析通过，双片切分 ${count} 处，逐字节输入与结束前修订通过。`
}
