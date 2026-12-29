import { createHash } from 'node:crypto'
import { existsSync, readFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { basename } from 'node:path'
import { pathToFileURL } from 'node:url'

const files = new Map()
const cases = []
const local = path => readFileSync(new URL(path, import.meta.url))
const sha256 = data => createHash('sha256').update(data).digest('hex')
const modules = '../node_modules/'
files.set('/', ['text/html; charset=utf-8', local('index.html')])
files.set('/style.css', ['text/css; charset=utf-8', local('style.css')])
files.set('/study.mjs', ['text/javascript', local('study.mjs')])
files.set('/bridge.mjs', ['text/javascript', local('bridge.mjs')])
files.set('/target/web/blunt.js', ['text/javascript', local('target/web/blunt.js')])
files.set('/target/web/blunt_bg.wasm', ['application/wasm', local('target/web/blunt_bg.wasm')])
files.set('/markdown-it.mjs', ['text/javascript', local(modules + 'markdown-it/dist/browser/markdown-it.esm.min.mjs')])
files.set('/marked.mjs', ['text/javascript', local(modules + 'marked/lib/marked.esm.js')])
const build = Object.fromEntries(Array.from(files, ([path, [, data]]) => [path, sha256(data)]))
files.set('/build.json', ['application/json', JSON.stringify(build)])

function add(group, name, md, html) {
  const path = '/cases/' + cases.length
  const sample = {
    group, name, path, md_bytes: Buffer.byteLength(md), html_bytes: Buffer.byteLength(html),
    md_sha256: sha256(md), expected_sha256: sha256(html),
  }
  cases.push(sample)
  files.set(path + '.md', ['application/octet-stream', md])
  files.set(path + '.html', ['application/octet-stream', html])
  return sample
}

function commonSamples() {
  const run = process.env.BLUNT_COMPARE_RUN
    ? pathToFileURL(process.env.BLUNT_COMPARE_RUN + '/')
    : new URL('../../../.tmp/compare/run/', import.meta.url)
  const manifest = new URL('checks.csv', run)
  if (!existsSync(manifest)) {
    if (process.env.BLUNT_COMPARE_RUN) throw new Error('指定目录缺少 checks.csv')
    return
  }
  const data = readFileSync(manifest)
  const checksum = sha256(data)
  const [header, ...rows] = data.toString('utf8').split(/\r?\n/)
  const columns = header.split(',')
  const keys = ['group', 'case', 'engine', 'status', 'error', 'bytes', 'out', 'input_sha256', 'expected', 'actual']
  if (keys.some(key => !columns.includes(key)) || new Set(columns).size !== columns.length) {
    throw new Error('请核对 checks.csv 表头')
  }
  const seen = new Map()
  for (const row of rows) {
    if (!row) continue
    const fields = row.split(',')
    const [group, name, engine, status, error, size, out, input, expected, actual] =
      keys.map(key => fields[columns.indexOf(key)])
    if (group !== 'common' && group !== 'document') continue
    if (!name || !engine || !/^[\w-]+$/.test(name) || !/^[\w-]+$/.test(engine)) {
      throw new Error('样本或引擎名无效')
    }
    if (!seen.has(name)) {
      const md = readFileSync(new URL('inputs/' + name + '.md', run))
      const html = readFileSync(new URL('inputs/' + name + '.html', run))
      const sample = add(group, name, md, html)
      sample.checks_sha256 = checksum
      sample.checked_engines = []
      seen.set(name, sample)
    }
    const sample = seen.get(name)
    if (sample.group !== group || status !== 'exact' || error || actual !== expected ||
        sample.md_sha256 !== input || sample.expected_sha256 !== expected ||
        size !== String(sample.md_bytes) || out !== String(sample.html_bytes) ||
        sample.checked_engines.includes(engine)) {
      throw new Error('样本与 checks.csv 不符 · ' + name + ' · ' + engine)
    }
    sample.checked_engines.push(engine)
  }
  if (!cases.length) throw new Error('checks.csv 中未找到共同样本')
  const coverage = new Set(cases.map(sample => sample.checked_engines.sort().join(',')))
  if (coverage.size !== 1) throw new Error('共同样本的引擎覆盖范围不一致')
}

const args = process.argv.slice(2)
if (args[0] === '--traces' && args.length <= 2) {
  const { traces } = await import('./traces/traces.mjs')
  const { frames } = await import('./traces/replay.mjs')
  for (const { name, id, md, html } of frames(traces(Number(args[1] ?? 64)))) {
    add('trace', name + '/' + id, md, html)
  }
} else if (args.length) {
  if (args[0] === '--traces' || args.length % 2) throw new Error('usage: node serve.mjs [--traces [distance] | case.md expected.html ...]')
  for (let i = 0; i < args.length; i += 2) {
    add('file', basename(args[i]), readFileSync(args[i]), readFileSync(args[i + 1]))
  }
} else {
  commonSamples()
}
if (!cases.length) {
  add('demo', 'common_short', '按 <kbd>Ctrl</kbd> 打开 [页面](/x)，输入 `ab`。',
    '<p>按 <kbd>Ctrl</kbd> 打开 <a href="/x">页面</a>，输入 <code>ab</code>。</p>\n')
  add('demo', 'common_plain', '按 **Ctrl** 打开 [页面](/x)，输入 `ab`。\n\n'.repeat(512),
    '<p>按 <strong>Ctrl</strong> 打开 <a href="/x">页面</a>，输入 <code>ab</code>。</p>\n'.repeat(512))
  add('demo', 'styles_short', '*<u>*+*</u>*', '<p><em><u><em>+</em></u></em></p>\n')
}
files.set('/cases.json', ['application/json', JSON.stringify(cases)])

const server = createServer((request, response) => {
  const file = files.get(request.url)
  if (!file || request.method !== 'GET' || request.headers.host !== '127.0.0.1:' + server.address().port) {
    response.writeHead(404).end()
    return
  }
  response.writeHead(200, {
    'Content-Type': file[0],
    'Cache-Control': 'no-store',
    'X-Content-Type-Options': 'nosniff',
    'Cross-Origin-Opener-Policy': 'same-origin',
    'Cross-Origin-Embedder-Policy': 'require-corp',
    'Cross-Origin-Resource-Policy': 'same-origin',
    'Content-Security-Policy': "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; frame-ancestors 'none'; base-uri 'none'",
  })
  response.end(file[1])
})
server.listen(0, '127.0.0.1', () => {
  console.log('http://127.0.0.1:' + server.address().port)
})
