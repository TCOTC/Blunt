const decoder = new TextDecoder("utf-8", {fatal: true})

export function readRevisions(bytes, write) {
  const header = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  for (let offset = 0; offset < bytes.length;) {
    const id = header.getUint32(offset, true)
    const size = header.getUint32(offset + 4, true)
    const end = offset + 8 + size
    if (end > bytes.length) throw new RangeError("修订内容不完整")
    write(id, decoder.decode(bytes.subarray(offset + 8, end)))
    offset = end
  }
}

export function nextFrame(run) {
  const id = requestAnimationFrame(run)
  return () => cancelAnimationFrame(id)
}

export function scheduleRevisions(index, view, commit, limit, signal, enqueue = nextFrame) {
  return new Promise((resolve, reject) => {
    let cancel
    let active = true
    function finish(settle, value) {
      if (!active) return
      active = false
      signal.removeEventListener("abort", abort)
      cancel?.()
      index.free()
      settle(value)
    }
    function abort() {
      finish(resolve, false)
    }
    function run() {
      if (!active) return
      cancel = undefined
      try {
        const start = performance.now()
        const range = view()
        if (!active) return
        const visible = index.flush_range(range.start, range.end, limit)
        const used = index.visited()
        const remaining = used && range.deferRest ? 0 : limit - used
        const rest = remaining && index.pending() ? index.flush(remaining) : null
        commit(visible, rest, start)
        if (!active) return
        if (index.pending()) cancel = enqueue(run)
        else finish(resolve, true)
      } catch (error) {
        finish(reject, error)
      }
    }
    if (!Number.isSafeInteger(limit) || limit < 1 || limit > 0xffffffff) {
      finish(reject, new RangeError("无效的修订批次大小"))
    } else if (signal.aborted) abort()
    else {
      signal.addEventListener("abort", abort, {once: true})
      try {
        cancel = enqueue(run)
      } catch (error) {
        finish(reject, error)
      }
    }
  })
}
