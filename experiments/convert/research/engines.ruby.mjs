import fs from 'node:fs'
import path from 'node:path'
import { WASI } from 'node:wasi'
import { RubyVM } from '@ruby/wasm-wasi'

const wasm = new URL(import.meta.resolve('@ruby/3.4-wasm-wasi/dist/ruby+stdlib.wasm'))
const module = await WebAssembly.compile(fs.readFileSync(wasm))
const wasip1 = new WASI({ version: 'preview1', preopens: { '/gems': path.resolve('gems') } })
const { vm } = await RubyVM.instantiateModule({ module, wasip1 })
vm.eval('$LOAD_PATH.unshift("/gems/lib"); require "kramdown"; require "json"')
const inputs = fs.readFileSync(0, 'utf8')
const results = vm.eval(`
  inputs = JSON.parse(${JSON.stringify(inputs)})
  JSON.generate({
    "kramdown" => inputs.map { |s| Kramdown::Document.new(s).to_html },
    "kramdown-literal" => inputs.map { |s| Kramdown::Document.new(s, parse_span_html: false).to_html },
  })
`)
process.stdout.write(results.toString())
