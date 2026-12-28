export const SPACE = 1
export const PUNCT = 2
export const CJK = 4
export const IDEOGRAPHIC_SELECTOR = 8
export const SEPARATOR = 16
export const QUOTE = 32

export function loadTable(buffer) {
  const [version, shift, width] = buffer
  if (version !== 1 || shift !== 6 || width !== 1) throw new Error("字符表格式不符")
  const start = 3 + (0x110000 >> shift)
  const pages = buffer.subarray(3, start)
  const bytes = buffer.subarray(start)
  if (pages.length !== start - 3 || bytes.length !== ((Math.max(...pages) + 1) << shift)) throw new Error("字符表长度不符")
  return { pages, bytes, shift }
}

function previous(text, end) {
  if (!end) return 32
  const unit = text.charCodeAt(end - 1)
  if ((unit & 0xfc00) === 0xdc00 && end >= 2) {
    const point = text.codePointAt(end - 2)
    if (point > 0xffff) return point
  }
  return unit
}

export function useTable(md, { pages, bytes, shift }) {
  const mask = (1 << shift) - 1
  function lookup(code) {
    return bytes[(pages[code >>> shift] << shift) | (code & mask)]
  }

  md.inline.State = class extends md.inline.State {
    scanDelims(start, canSplitWord) {
      const source = this.src
      const marker = source.charCodeAt(start)
      let end = start + 1
      while (end < this.posMax && source.charCodeAt(end) === marker) end++
      const length = end - start
      const prev = previous(source, start)
      let left = lookup(prev)
      let east = left & (CJK | IDEOGRAPHIC_SELECTOR)
      if (prev >= 0xfe00 && prev <= 0xfe0e) {
        const base = lookup(previous(source, start - 1))
        if (!(base & SEPARATOR)) left = base
        east = base & (prev === 0xfe01 ? CJK | QUOTE : CJK)
      }
      const right = end === this.posMax ? SPACE : lookup(source.codePointAt(end))
      if ((left | right) & SPACE) {
        return { can_open: !(right & SPACE), can_close: !(left & SPACE), length }
      }
      const both = canSplitWord && (east || (right & CJK))
      return {
        can_open: Boolean(both || (left & PUNCT) || (canSplitWord && !(right & PUNCT))),
        can_close: Boolean(both || (right & PUNCT) || (canSplitWord && !(left & PUNCT))),
        length,
      }
    }
  }
}
