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

function checkGraphemes() {
  const segmenter = new Intl.Segmenter("zh", { granularity: "grapheme" })
  const split = text => Array.from(segmenter.segment(text), part => part.segment)
  for (const [lead, body, tail] of [
    ["中文，停顿。……！？", "标点、引号“”", "结束。"],
    ["e\u0301👩‍💻🇨🇳🇯🇵🇬", "e\u0301👩‍💻", "👨‍👩‍👧‍👦，e\u0301🇨🇳"],
    ["e", "\u0301甲", "\u0301乙"],
    ["🇨", "🇳", "🇯"],
    ["क्‍ष", "👩‍", "💻🇨🇳🇯"],
    ["क्", "ष", "\u094dष"],
  ]) {
    const source = lead + "**" + body + "**" + tail
    const close = lead.length + body.length + 4
    const steps = Array.from({ length: source.length }, (_, i) => i + 1)
    for (const cuts of [steps, ...steps.map(n => [n, source.length])]) {
      const preview = new StrongPreview(source.length, segmenter)
      const chars = preview.characters
      let shown = 0
      let painted = ""
      for (const n of cuts) {
        const raw = source.slice(0, n)
        const old = chars.length
        const suffix = preview.advance(raw, false)
        if (suffix && shown === old) painted += suffix
        const text = raw.replace(/[\ud800-\udbff]$/, "")
        const expected = split(text.slice(0, lead.length))
        const start = text.length < close ? Infinity : expected.length
        if (start !== Infinity) expected.push(...split(body))
        const end = text.length < close ? Infinity : expected.length
        expected.push(...split(text.slice(close)))
        expect(chars, expected)
        expect([preview.releasedUnits], [start === Infinity ? Math.min(text.length, lead.length) : text.length])
        expect([preview.strongStart, preview.strongEnd], [start, end])
        painted += chars.slice(shown).join("")
        if (painted !== expected.join("")) throw new Error("已显示文字丢失 " + raw)
        shown = chars.length
      }
      preview.advance(source, true)
      if (chars.join("") !== painted) throw new Error("定稿内容变化")
      preview.dispose()
    }
  }
  const marks = "\u0301".repeat(256)
  for (const [head, tail, visible, suffix] of [
    ["e", marks + "。", "e" + marks + "。", marks],
    ["👩‍", "💻", "👩‍💻", "💻"],
    ["👩" + marks + "\u200d", "💻", "👩" + marks + "\u200d💻", "💻"],
    ["a" + marks + "\u200d", "💻", "a" + marks + "\u200d💻"],
    ["👩\u200d\u0301", "💻", "👩\u200d\u0301💻"],
    ["甲\r", "\n乙", "甲\r\n乙", "\n"],
    ["前**未\r", "\n\r\n**词**后", "前**未\r\n\r\n词后"],
    ["前\ud83c", "\udf0f", "前🌏"],
    ["前\ud83c", "", "前\ufffd"],
  ]) {
    const source = head + tail
    const preview = new StrongPreview(source.length, segmenter)
    preview.advance(head, false)
    expect([preview.advance(source, true)], [suffix])
    preview.advance(source, true)
    expect(preview.characters, split(visible))
  }
  for (const [source, visible, final] of [
    ["e\u0301[**甲**", "e\u0301", "e\u0301[甲"],
    ["前**[甲]**", "前", "前[甲]"],
    ["前[题](u)**&amp;**", "前", "前[题](u)&amp;"],
  ]) {
    for (const parts of [[source], source.split("")]) {
      const preview = new StrongPreview(source.length, segmenter)
      let raw = ""
      for (const part of parts) {
        raw += part
        preview.advance(raw, false)
      }
      expect(preview.characters, split(visible))
      expect([preview.releasedUnits], [visible.length])
      preview.advance(source, true)
      expect(preview.characters, split(final))
      expect([preview.releasedUnits], [source.length])
    }
  }
  for (const [source, max] of [["**甲****乙**", 10], ["[a][id]\n[id]: /u\n", 18], ["🌏", 1]]) {
    const preview = new StrongPreview(max, segmenter)
    let rejected = false
    try {
      preview.advance(source, false)
    } catch {
      rejected = true
    }
    if (!rejected || preview.session) throw new Error("错误后会话未关闭")
    preview.advance(source, true)
    expect(preview.characters, [])
    preview.dispose()
  }
  const cancelled = new StrongPreview(3, segmenter)
  cancelled.advance("前\ud83c", false)
  cancelled.dispose()
  cancelled.advance("前🌏", true)
  expect(cancelled.characters, ["前"])

  const body = "e" + "\u0301🏻\u200d\ufe0f".repeat(128)
  const measured = {
    units: 0,
    segment(text) {
      this.units += text.length
      return segmenter.segment(text)
    },
  }
  const stream = new StrongPreview(body.length + 1, measured)
  let raw = ""
  for (const char of body) {
    raw += char
    stream.advance(raw, false)
  }
  stream.advance(raw + "。", true)
  expect(stream.characters, split(body + "。"))
  if (measured.units > 2 * raw.length) throw new Error("连续扩展字符重复分段")

  const lead = "甲".repeat(128) + "e"
  const held = lead + "\u0301[**乙**"
  const source = held + "丙".repeat(128)
  measured.units = 0
  const waiting = new StrongPreview(source.length, measured)
  waiting.advance(lead, false)
  expect([waiting.advance(held, false)], ["\u0301"])
  const units = measured.units
  for (let n = held.length + 1; n <= source.length; n++) waiting.advance(source.slice(0, n), false)
  expect([measured.units, waiting.characters.join("")], [units, lead + "\u0301"])
  waiting.advance(source, true)
  expect(waiting.characters, split(source.replaceAll("**", "")))
  if (measured.units > 2 * source.length) throw new Error("稳定前缀重复分段")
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
  checkGraphemes()
  return `增量解析通过，双片切分 ${count} 处，逐字节输入、稳定边界、结束前修订和预览定稿通过。`
}
