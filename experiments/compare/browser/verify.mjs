import { readFileSync } from 'node:fs'
import { firstDifference, loadBlunt, verifyBlunt } from './bridge.mjs'

const args = process.argv.slice(2)
if (args.length % 2) throw new Error('usage: node verify.mjs [case.md expected.html] ...')
const moduleBytes = readFileSync(new URL('./target/web/blunt_bg.wasm', import.meta.url))
const blunt = await loadBlunt(moduleBytes)
verifyBlunt(blunt)
console.log('Blunt Wasm ABI OK')
for (let i = 0; i < args.length; i += 2) {
  const md = readFileSync(args[i])
  const expected = readFileSync(args[i + 1])
  const source = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(md)
  for (const output of [blunt.convert(source), blunt.convertBytes(md)]) {
    const at = firstDifference(output, expected)
    if (at !== null) throw new Error(args[i] + ': first difference at byte ' + at)
  }
  console.log(args[i], md.length, expected.length, 'OK')
}
