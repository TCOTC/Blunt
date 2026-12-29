import { execFileSync } from 'node:child_process'
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { traces } from './traces.mjs'
import { check, frames } from './replay.mjs'

function exportPairs(data, target) {
  let directory
  if (target) {
    directory = resolve(target)
    mkdirSync(directory)
  } else {
    const root = fileURLToPath(new URL('../../../../.tmp/compare/', import.meta.url))
    mkdirSync(root, { recursive: true })
    directory = mkdtempSync(join(root, 'traces-'))
  }
  console.log(directory)
  const names = []
  for (const { name, id, md, html } of frames(data)) {
    const stem = String(names.length).padStart(3, '0') + '-' + name + '-' + id
    writeFileSync(join(directory, stem + '.md'), md)
    writeFileSync(join(directory, stem + '.html'), html)
    names.push(stem)
  }
  return { directory, names }
}

function verifyPairs({ directory, names }) {
  execFileSync('python', ['-B', '-X', 'utf8', 'frames.py', directory], {
    cwd: new URL('../../', import.meta.url), stdio: 'inherit',
  })
  const verify = fileURLToPath(new URL('../verify.mjs', import.meta.url))
  const files = names.flatMap(name => [name + '.md', name + '.html'])
  execFileSync(process.execPath, [verify, ...files], { cwd: directory, stdio: 'inherit' })
  console.log('Blunt Wasm string + bytes OK', names.length)
}

const args = process.argv.slice(2)
const data = traces(args[0]?.startsWith('--') ? 64 : Number(args.shift() ?? 64))
const [mode, target, ...extra] = args
if (!mode) {
  for (const _ of frames(data)) {}
  writeFileSync(1, JSON.stringify(data) + '\n')
} else if (mode === '--frames' && args.length === 1) {
  const rows = Array.from(frames(data), ({ name, id, md, html }) => [name + '/' + id, md, html])
  writeFileSync(1, JSON.stringify(rows) + '\n')
} else if (mode === '--wasm' && args.length === 1) {
  const { loadBlunt } = await import('../bridge.mjs')
  const raw = readFileSync(new URL('../target/web/blunt_bg.wasm', import.meta.url))
  const blunt = await loadBlunt(raw)
  const encoder = new TextEncoder()
  console.log('string', check(data, blunt.convert))
  console.log('bytes', check(data, source => blunt.convertBytes(encoder.encode(source))))
} else if (!extra.length && (mode === '--verify' || (mode === '--pairs' && target))) {
  const pairs = exportPairs(data, target)
  if (mode === '--verify') verifyPairs(pairs)
} else {
  throw new Error('usage: node emit.mjs [distance] [--verify [new-directory] | --wasm | --frames | --pairs new-directory]')
}
