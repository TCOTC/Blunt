import { readFileSync } from 'node:fs'
import { createInterface } from 'node:readline'

async function renderer(id) {
  if (id === 'markdown-it') {
    const { default: MarkdownIt } = await import('markdown-it')
    const md = new MarkdownIt({
      html: true,
      xhtmlOut: true,
      breaks: false,
      linkify: false,
      typographer: false,
      highlight: null,
    })
    return source => md.render(source)
  }
  const { Marked } = await import('marked')
  const md = new Marked({ async: false, gfm: true, breaks: false, pedantic: false, silent: false })
  return source => md.parse(source)
}

function write(data) {
  return new Promise((resolve, reject) => {
    process.stdout.write(data, error => error ? reject(error) : resolve())
  })
}

async function preview(convert) {
  const html = convert()
  await write('OK ' + html.length + '\n')
  await write(html)
  return html.length
}

async function main() {
  const [, , id, path] = process.argv
  if (process.argv.length !== 4 || !['markdown-it', 'marked'].includes(id)) return 'args'
  let stage = 'input'
  try {
    const bytes = readFileSync(path)
    stage = 'utf8'
    const source = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(bytes)
    stage = 'load'
    const render = await renderer(id)
    const convert = () => Buffer.from(render(source), 'utf8')
    stage = 'render'
    const size = await preview(convert)
    const lines = createInterface({ input: process.stdin, terminal: false, crlfDelay: Infinity })
    for await (const line of lines) {
      if (!/^[0-9]+$/.test(line)) return 'count'
      const n = Number(line)
      if (!Number.isSafeInteger(n) || !Number.isSafeInteger(size * n)) return 'count'
      if (n === 0) return

      let total = 0
      const start = process.hrtime.bigint()
      for (let i = 0; i < n; i++) total += convert().length
      const elapsed = process.hrtime.bigint() - start
      if (total !== size * n) return 'drift'
      await write(elapsed + ' ' + total + '\n')
    }
  } catch {
    return stage
  }
}

const failure = await main()
if (failure) {
  await write('ERR ' + failure + '\n')
  process.exitCode = 1
}
