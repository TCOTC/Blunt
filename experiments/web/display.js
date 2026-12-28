import init, { Revisions, render_references } from "./target/web/blunt_web_check.js"
import { nextFrame, readRevisions, scheduleRevisions } from "./revisions.js"

await init()

const count = 1024
const height = 24
const size = 16
const definitions = ["[x]: /one", "[y]: /two"]
const methods = ["full", "local", "frames", "window"]

function check(ok, label) {
  if (!ok) throw new Error(label)
}

function fixture(stride) {
  const rows = Array.from({length: count}, (_, i) => (count - i - 1) % stride === 0
    ? i + " 见 [文档][x] 以及 [y]，前 **强调 [后**][x]。"
    : i + " 普通文字和 **强调** 以及 `行内代码`。")
  const text = rows.join("\n\n") + "\n\n" + definitions.join("\n")
  return {rows, text, expected: render_references(text)}
}

function stage() {
  const panel = document.createElement("section")
  panel.style.cssText = "overflow:auto;overflow-anchor:none;width:720px;height:" + height * size + "px"
  const body = document.createElement("article")
  body.className = "revision-sample"
  const style = document.createElement("style")
  style.textContent = ".revision-sample p{margin:0;white-space:nowrap;line-height:" + height + "px;height:" + height + "px}"
  panel.append(style, body)
  document.body.prepend(panel)
  return {panel, body}
}

function task(run) {
  const channel = new MessageChannel()
  function close() {
    channel.port1.close()
    channel.port2.close()
  }
  channel.port1.onmessage = () => {
    close()
    run()
  }
  channel.port2.postMessage(null)
  return close
}

async function measure(sample, method, limit, enqueue) {
  const {panel, body} = stage()
  const index = new Revisions()
  const windowed = method === "window" || method === "priority"
  const values = sample.rows.map(row => index.paragraph(row))
  const controller = new AbortController()
  let first = windowed ? count - size : 0
  let nodes
  function mount(offset) {
    first = offset
    const end = windowed ? first + size : count
    body.style.paddingBlock = first * height + "px " + (count - end) * height + "px"
    body.innerHTML = values.slice(first, end).join("")
    nodes = Array.from(body.children)
  }
  mount(first)
  panel.scrollTop = panel.scrollHeight
  const original = nodes.map(node => node.firstChild)
  let frames = 0
  let peak = 0
  let work = 0
  let parse = 0
  let visible
  let last
  let arrival
  let release = true
  function view() {
    if (method === "local") return {start:0, end:0}
    const start = Math.floor(panel.scrollTop / height)
    return {start, end:start + size, deferRest:method === "priority"}
  }
  function write(id, html) {
    check(html.startsWith("<p>") && html.endsWith("</p>\n"), "段落类型")
    values[id] = html
    const node = nodes[id - first]
    if (node) node.innerHTML = html.slice(3, -5)
  }
  function record(start) {
    check(panel.scrollHeight === count * height, "行高变化")
    last = performance.now()
    visible ??= last - arrival
    const elapsed = last - start
    peak = Math.max(peak, elapsed)
    work += elapsed
    frames++
  }
  function commit(front, rest, start) {
    parse += performance.now() - start
    readRevisions(front, write)
    if (rest) readRevisions(rest, write)
    record(start)
    if (frames === 1) check(nodes.at(-1).querySelectorAll("a").length === 3, "视口未及时更新")
  }
  try {
    await new Promise(enqueue)
    await new Promise(enqueue)
    arrival = performance.now()
    if (method === "full") {
      await new Promise(enqueue)
      const start = performance.now()
      const html = render_references(sample.text)
      parse = performance.now() - start
      body.innerHTML = html
      record(start)
    } else {
      for (const def of definitions) check(index.define(def), "定义失败")
      const delay = performance.now() - arrival
      parse = work = peak = delay
      release = false
      const completed = await scheduleRevisions(index, view, commit, method === "local" ? count : limit, controller.signal, enqueue)
      check(completed, "意外取消")
    }
    const expected = sample.expected.split("\n").slice(0, -1)
    check(expected.length === count, "全文段落数")
    if (method !== "full") check(values.join("") === sample.expected, "修订数据")
    function verify() {
      for (const [i, node] of Array.from(body.children).entries()) {
        check(node.outerHTML === expected[first + i], "段落内容 " + (first + i))
        if (method !== "full") check(!node.textContent.includes("[文档][x]"), "未完成修订")
      }
    }
    verify()
    if (method !== "full") {
      for (const [i, node] of nodes.entries()) {
        if (!sample.rows[first + i].includes("[x]")) check(node.firstChild === original[i] && node.isConnected, "无关段落被替换")
      }
    }
    if (windowed) {
      for (const offset of [0, count / 2, count - size]) {
        mount(offset)
        panel.scrollTop = height * offset
        verify()
      }
    }
    return [frames, parse, work, peak, visible, last - arrival]
  } finally {
    if (release) index.free()
    panel.remove()
  }
}

const columns = "affected,method,round,limit,batches,parse_us,work_us,peak_us,visible_us,done_us"

async function recordSample(sample, method, round, limit, enqueue) {
  const [frames, ...times] = await measure(sample, method, limit, enqueue)
  return [method, round, limit, frames, ...times.map(t => Math.round(t * 1000))].join(",")
}

export async function display(rounds = 4, limit = 128, tasks = false) {
  const data = [columns]
  for (const stride of [count, 16, 1]) {
    const sample = fixture(stride)
    for (let round = -1; round < rounds; round++) {
      for (let i = 0; i < methods.length; i++) {
        const method = methods[(i + round + methods.length) % methods.length]
        const row = await recordSample(sample, method, round, limit, tasks ? task : nextFrame)
        if (round >= 0) data.push(count / stride + "," + row)
      }
    }
  }
  return data.join("\n")
}

export async function batchSizes() {
  const data = [columns]
  const sample = fixture(1)
  const limits = [16, 64, 128, 256, 512, 1024]
  for (let round = -1; round < limits.length; round++) {
    for (const limit of limits) {
      const variants = round % 2 ? ["window", "priority"] : ["priority", "window"]
      for (const method of variants) {
        const row = await recordSample(sample, method, round, limit, task)
        if (round >= 0) data.push(count + "," + row)
      }
    }
    limits.push(limits.shift())
  }
  return data.join("\n")
}

export async function checkReadingPosition(preserve = true) {
  const {panel, body} = stage()
  const index = new Revisions()
  const controller = new AbortController()
  body.className = ""
  panel.style.width = "360px"
  const rows = Array.from({length:128}, (_, i) => i + " 阅读 " + "[文档][x] ".repeat(12))
  body.innerHTML = rows.map(row => index.paragraph(row)).join("")
  const nodes = Array.from(body.children)
  const anchor = nodes[96]
  panel.scrollTop = anchor.getBoundingClientRect().top - panel.getBoundingClientRect().top + 5
  const initial = anchor.getBoundingClientRect().top
  let drift = 0
  let moves = 0
  let reading
  let previous
  function lowerBound(before) {
    let lo = 0
    let hi = nodes.length
    while (lo < hi) {
      const mid = (lo + hi) >>> 1
      if (before(nodes[mid].getBoundingClientRect())) lo = mid + 1
      else hi = mid
    }
    return lo
  }
  function view() {
    const bounds = panel.getBoundingClientRect()
    const start = lowerBound(rect => rect.bottom <= bounds.top)
    const end = lowerBound(rect => rect.top < bounds.bottom)
    reading = nodes[start]
    previous = reading.getBoundingClientRect().top
    return {start, end}
  }
  function apply(id, html) {
    nodes[id].innerHTML = html.slice(3, -5)
  }
  index.define(definitions[0])
  try {
    await scheduleRevisions(index, view, (front, rest) => {
      readRevisions(front, apply)
      if (rest) readRevisions(rest, apply)
      if (preserve) panel.scrollTop += reading.getBoundingClientRect().top - previous
      drift = Math.max(drift, Math.abs(anchor.getBoundingClientRect().top - initial))
      moves++
    }, 16, controller.signal, task)
    check(body.innerHTML === render_references(rows.join("\n\n") + "\n\n" + definitions[0]), "换行后结构")
    if (preserve) check(drift < 1, "阅读位置偏移")
    return {moves, drift}
  } finally {
    panel.remove()
  }
}
