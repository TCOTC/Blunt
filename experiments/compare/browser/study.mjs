import MarkdownIt from '/markdown-it.mjs'
import { Marked } from '/marked.mjs'
import { firstDifference, loadBlunt, verifyBlunt } from './bridge.mjs'

const byId = id => document.getElementById(id)
const fields = document.querySelector('fieldset')
const select = byId('sample')
const repeats = byId('repeats')
const state = byId('state')
const rows = byId('rows')
const encoder = new TextEncoder()
const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true })
const pause = () => new Promise(resolve => setTimeout(resolve, 0))
const samples = []
const page = crypto.randomUUID()
let build
let blunt

const peers = [
  ['markdown-it', () => {
    const parser = new MarkdownIt({
      html: true, xhtmlOut: true, breaks: false, linkify: false, typographer: false, highlight: null,
    })
    return source => parser.render(source)
  }],
  ['marked', () => {
    const parser = new Marked({ async: false, gfm: true, breaks: false, pedantic: false, silent: false })
    return source => parser.parse(source)
  }],
]

function engines(blunt, wasmOnly) {
  const entries = [blunt, { id: 'blunt-bytes', convert: blunt.convertBytes }]
  if (wasmOnly) return entries
  for (const [id, create] of peers) {
    const render = create()
    entries.push({ id, convert: source => {
      const html = render(source)
      if (typeof html !== 'string') throw new TypeError('预期同步返回 HTML 字符串')
      return encoder.encode(html)
    } })
  }
  return entries
}

async function get(path) {
  const response = await fetch(path)
  if (!response.ok) throw new Error(path + ' HTTP ' + response.status)
  return response
}

async function bytes(path) {
  return new Uint8Array(await (await get(path)).arrayBuffer())
}

async function digest(data) {
  const hash = await crypto.subtle.digest('SHA-256', data)
  return Array.from(new Uint8Array(hash), b => b.toString(16).padStart(2, '0')).join('')
}

function limit({ md_bytes, html_bytes }) {
  return Math.max(1, Math.min(1000, Math.floor(1048576 / (md_bytes + html_bytes))))
}

function selection() {
  const selected = samples[select.selectedIndex]
  for (const row of rows.rows) {
    if (row.sectionRowIndex === select.selectedIndex) row.setAttribute('aria-current', 'true')
    else row.removeAttribute('aria-current')
  }
  byId('limit').textContent = '预热后轮换顺序，本例每批最多 ' + limit(selected) + ' 次。'
}

function draw(sample, result) {
  const row = rows.rows[samples.indexOf(sample)]
  while (row.cells.length > 3) row.deleteCell(-1)
  if (result?.error) {
    const cell = row.insertCell()
    cell.colSpan = 4
    cell.className = 'fail'
    cell.textContent = result.error
    return
  }
  for (let i = 0; i < 4; i++) {
    const check = result?.checks?.[i]
    const cell = row.insertCell()
    if (!check) {
      cell.textContent = '—'
      continue
    }
    const pass = check.first_difference === null
    cell.className = pass ? 'pass' : 'fail'
    cell.textContent = check.error || (pass ? '一致' : '差异 ' + check.first_difference)
  }
}

async function verify(sample, candidates, result) {
  const md = await bytes(sample.path + '.md')
  const expected = await bytes(sample.path + '.html')
  if (md.length !== sample.md_bytes || expected.length !== sample.html_bytes) throw new Error('样本长度已变化')
  if (await digest(md) !== sample.md_sha256 || await digest(expected) !== sample.expected_sha256) {
    throw new Error('样本摘要已变化')
  }
  const source = decoder.decode(md)
  const input = id => id === 'blunt-bytes' ? md : source
  const check = ({ id, convert }) => {
    try {
      const actual = convert(input(id))
      if (!(actual instanceof Uint8Array) || candidates[0].isWasmView(actual)) {
        throw new Error('预期独立的 HTML 字节数组')
      }
      const first_difference = firstDifference(actual, expected)
      const data = { id, html_bytes: actual.length, first_difference }
      if (first_difference !== null) {
        data.actual_byte = actual[first_difference] ?? null
        data.expected_byte = expected[first_difference] ?? null
      }
      return data
    } catch (error) {
      return { id, error: String(error) }
    }
  }
  result.checks = candidates.map(check)
  result.exact = result.checks.every(check => check.first_difference === null)
  return { input, expected }
}

function batch(convert, source, count, expected) {
  let total = 0
  let last
  const start = performance.now()
  for (let i = 0; i < count; i++) {
    last = convert(source)
    total += last.length
  }
  const elapsed = performance.now() - start
  if (!(elapsed > 0) || !Number.isFinite(elapsed)) throw new Error('本批计时无效，请调整每批次数')
  if (total !== count * expected.length) throw new Error('本批输出总长度变化')
  const offset = firstDifference(last, expected)
  if (offset !== null) throw new Error('本批末次输出差异 ' + offset)
  return { repeats: count, elapsed_ms: elapsed, sum_output_bytes: total }
}

async function measure(report, candidates, { input, expected }) {
  const sample = report.samples[0]
  const count = Math.min(report.requested_repeats, limit(sample))
  const foreground = async () => {
    await pause()
    report.hidden ||= document.hidden
    report.focus_lost ||= !document.hasFocus()
    if (report.hidden || report.focus_lost) throw new Error('页面失去焦点或进入后台，已中止计时')
  }
  report.warmup_repeats = Math.min(3, count)
  state.textContent = '输出一致，正在预热'
  for (const { id, convert } of candidates) {
    await foreground()
    const source = input(id)
    for (let i = 0; i < report.warmup_repeats; i++) {
      if (firstDifference(convert(source), expected) !== null) throw new Error('预热时输出变化 · ' + id)
    }
  }
  state.textContent = '正在计时'
  for (let round = 1; round <= candidates.length; round++) {
    for (let i = 0; i < candidates.length; i++) {
      const { id, convert } = candidates[(round - 1 + i) % candidates.length]
      await foreground()
      const stats = batch(convert, input(id), count, expected)
      report.batches.push({ round, id, ...stats })
    }
  }
  await foreground()
  byId('elapsed').textContent = candidates.map(({ id }) => {
    const values = report.batches.filter(row => row.id === id).map(row => row.elapsed_ms.toFixed(3))
    return id + '　' + values.join(' / ')
  }).join('\n')
  byId('timings').hidden = false
  report.timing_valid = true
  return sample.name + ' · 每批 ' + count + ' 次'
}

async function run(mode) {
  const timed = mode === 'measure' || mode === 'inputs'
  if (fields.disabled || (timed && !repeats.reportValidity())) return
  fields.disabled = true
  byId('copy').disabled = true
  byId('copied').textContent = ''
  byId('results').textContent = ''
  byId('timings').hidden = true
  for (const sample of samples) draw(sample)
  const report = {
    page, mode, started_at: new Date().toISOString(), browser: navigator.userAgent, isolated: crossOriginIsolated,
    build_sha256: build, hidden: document.hidden, focus_lost: !document.hasFocus(),
    samples: [], batches: [], completed: false, timing_valid: timed ? false : null,
  }
  const visibility = () => { report.hidden ||= document.hidden }
  const blur = () => { report.focus_lost = true }
  document.addEventListener('visibilitychange', visibility)
  window.addEventListener('blur', blur)
  state.textContent = '正在核对'
  try {
    if (mode === 'abi' || mode === 'all') verifyBlunt(blunt)
    if (mode === 'abi') {
      report.completed = true
      state.textContent = 'Wasm 字节、错误及输出生命周期核对通过'
      return
    }
    const candidates = engines(blunt, mode === 'inputs')
    const targets = mode === 'all' ? samples : [samples[select.selectedIndex]]
    let verified
    for (const sample of targets) {
      const result = { ...sample, exact: false }
      report.samples.push(result)
      state.textContent = '核对 ' + report.samples.length + ' / ' + targets.length + ' · ' + sample.name
      try {
        verified = await verify(sample, candidates, result)
      } catch (error) {
        result.error = String(error)
      }
      draw(sample, result)
    }
    const passed = report.samples.filter(row => row.exact).length
    const summary = '输出一致 ' + passed + ' / ' + targets.length
    if (timed && passed === 1) {
      report.requested_repeats = repeats.valueAsNumber
      const entries = mode === 'inputs' ? candidates : candidates.filter(entry => entry.id !== 'blunt-bytes')
      state.textContent = await measure(report, entries, verified)
    } else {
      state.textContent = summary + (timed ? ' · 已跳过计时' : '')
    }
    report.completed = passed === targets.length
  } catch (error) {
    report.error = String(error)
    state.textContent = '未完成 · ' + report.error
  } finally {
    await pause()
    visibility()
    report.focus_lost ||= !document.hasFocus()
    if (report.hidden || report.focus_lost) {
      if (timed) report.timing_valid = false
      state.textContent = '页面失去焦点或进入后台，结果仅供排查'
    }
    report.finished_at = new Date().toISOString()
    document.removeEventListener('visibilitychange', visibility)
    window.removeEventListener('blur', blur)
    byId('results').textContent = JSON.stringify(report, null, 2)
    byId('copy').disabled = false
    fields.disabled = false
  }
}

for (const mode of ['all', 'abi', 'verify', 'measure', 'inputs']) {
  byId(mode).addEventListener('click', () => run(mode))
}
byId('copy').addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(byId('results').textContent)
    byId('copied').textContent = '已复制'
  } catch {
    document.querySelector('details').open = true
    byId('copied').textContent = '请手动复制下方 JSON'
  }
})
select.addEventListener('change', selection)

try {
  build = await (await get('/build.json')).json()
  const path = '/target/web/blunt_bg.wasm'
  const raw = await bytes(path)
  if (await digest(raw) !== build[path]) throw new Error('Wasm 产物摘要不符')
  blunt = await loadBlunt(raw)
  const headers = document.querySelectorAll('th[data-peer]')
  if (headers.length !== peers.length) throw new Error('请核对对照引擎')
  headers.forEach((cell, i) => { cell.textContent = peers[i][0] })
  samples.push(...await (await get('/cases.json')).json())
  if (!samples.length) throw new Error('样本清单为空')
  for (const sample of samples) {
    select.add(new Option(sample.name, sample.path))
    const row = rows.insertRow()
    const name = document.createElement('th')
    name.scope = 'row'
    name.textContent = sample.name
    row.append(name)
    row.insertCell().textContent = sample.md_bytes
    row.insertCell().textContent = sample.html_bytes
    draw(sample)
  }
  const label = { demo: '内置样本', file: '指定文件', trace: '逐帧全文核对' }
  if (samples[0].group === 'trace') {
    byId('measure').disabled = true
    byId('inputs').disabled = true
    repeats.disabled = true
    byId('limit').hidden = true
  }
  byId('source').textContent = (label[samples[0].group] || '共同样本') + ' · ' + samples.length
  selection()
  fields.disabled = false
  state.textContent = '请选择核对方式'
} catch (error) {
  state.textContent = '加载失败 · ' + error.message
}
