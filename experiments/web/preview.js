import init, { Session } from "./target/web/blunt_web_check.js"

await init()

const encoder = new TextEncoder()
const decoder = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true })

export class StrongPreview {
  session = new Session()
  received = 0
  written = 0
  released = 0
  characters = []
  strongStart = Infinity
  strongEnd = Infinity

  constructor(maxLength, segmenter) {
    this.bytes = new Uint8Array(maxLength * 3)
    this.segmenter = segmenter
  }

  append(start, end) {
    const text = decoder.decode(this.bytes.subarray(start, end))
    for (const { segment } of this.segmenter.segment(text)) this.characters.push(segment)
  }

  advance(raw, done) {
    if (!this.session) return
    const chunk = raw.slice(this.received)
    if (chunk) {
      this.received = raw.length
      this.written += encoder.encodeInto(chunk, this.bytes.subarray(this.written)).written
      const events = this.session.push(chunk)
      if (events.length) {
        if (events.length !== 3 || events[0] !== 1 || this.span) throw new Error("示例仅支持单处加粗")
        this.span = events.subarray(1)
      }
    }
    let end = this.session.stable_end()
    if (done) {
      const events = this.session.finish()
      this.session = null
      if (events.length) throw new Error("示例包含其他语法")
      end = this.written
    }
    if (this.span && this.strongStart === Infinity) {
      const [start, stop] = this.span
      if (end < stop + 2) return
      this.append(this.released, start - 2)
      this.strongStart = this.characters.length
      this.append(start, stop)
      this.strongEnd = this.characters.length
      this.released = stop + 2
    }
    if (end > this.released) this.append(this.released, end)
    this.released = end
  }

  dispose() {
    this.session?.free()
    this.session = null
  }
}
