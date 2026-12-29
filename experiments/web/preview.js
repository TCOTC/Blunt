import init, { Session } from "./target/web/blunt_web_check.js"

await init()

const encoder = new TextEncoder()
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })

export class StrongPreview {
  received = 0
  written = 0
  released = 0
  releasedUnits = 0
  characters = []
  strongStart = Infinity
  strongEnd = Infinity

  constructor(maxLength, segmenter) {
    this.bytes = new Uint8Array(maxLength * 3)
    this.segmenter = segmenter
    this.session = new Session()
  }

  append(start, end) {
    if (start === end) return
    const text = decoder.decode(this.bytes.subarray(start, end))
    this.releasedUnits += text.length
    const length = this.characters.length
    const join = length && length !== this.strongStart && length !== this.strongEnd
    const tail = join ? this.characters.pop() : ""
    if (tail.length > 2 && !/[^\p{Grapheme_Extend}\p{Emoji_Modifier}\u200d]/u.test(text)) {
      this.characters.push(tail + text)
      return text
    }
    for (const { segment } of this.segmenter.segment(tail + text)) this.characters.push(segment)
    if (tail && this.characters[length - 1].length > tail.length) {
      return this.characters[length - 1].slice(tail.length)
    }
  }

  advance(raw, done) {
    if (!this.session) return
    const last = raw.charCodeAt(raw.length - 1)
    const received = !done && last >= 0xd800 && last <= 0xdbff ? raw.length - 1 : raw.length
    const chunk = raw.slice(this.received, received)
    if (chunk) {
      const { read, written } = encoder.encodeInto(chunk, this.bytes.subarray(this.written))
      if (read !== chunk.length) {
        this.dispose()
        throw new RangeError("超出预览缓冲区")
      }
      this.received = received
      this.written += written
      const events = this.session.push_sparse(chunk)
      if (events) {
        if (events.length !== 3 || events[0] !== 1 || this.span) {
          this.dispose()
          throw new Error("示例仅支持单处加粗")
        }
        this.span = events.subarray(1)
      }
    }
    let end = this.session.stable_end()
    if (done) {
      const session = this.session
      this.session = null
      const events = session.finish()
      if (events.length) throw new Error("示例包含其他语法")
      end = this.written
    }
    let suffix
    if (this.span && this.strongStart === Infinity) {
      const [start, stop] = this.span
      const prefix = Math.min(end, start - 2)
      suffix = this.append(this.released, prefix)
      this.released = prefix
      if (end < stop + 2) return suffix
      this.strongStart = this.characters.length
      this.append(start, stop)
      this.strongEnd = this.characters.length
      this.released = stop + 2
      this.releasedUnits += 4
    }
    if (end > this.released) suffix = this.append(this.released, end) ?? suffix
    this.released = end
    return suffix
  }

  dispose() {
    this.session?.free()
    this.session = null
    this.bytes = null
  }
}
