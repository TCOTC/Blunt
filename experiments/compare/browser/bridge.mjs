import init, { render, renderBytes } from './target/web/blunt.js'

export async function loadBlunt(moduleOrPath) {
  const wasm = await init(moduleOrPath === undefined ? undefined : { module_or_path: moduleOrPath })
  return {
    id: 'blunt',
    convert: render,
    convertBytes: renderBytes,
    isWasmView: bytes => bytes.buffer === wasm.memory.buffer,
  }
}

export function firstDifference(a, b) {
  const end = Math.min(a.length, b.length)
  for (let i = 0; i < end; i++) if (a[i] !== b[i]) return i
  return a.length === b.length ? null : end
}

export function verifyBlunt(blunt) {
  const utf8 = new TextEncoder()
  const check = (bytes, expected) => {
    if (!(bytes instanceof Uint8Array) || blunt.isWasmView(bytes)) {
      throw new Error('expected an independent Uint8Array')
    }
    const offset = firstDifference(bytes, utf8.encode(expected))
    if (offset !== null) throw new Error('HTML differs at byte ' + offset)
  }
  const fails = (fn, message) => {
    try {
      fn()
    } catch (error) {
      if (String(error) === message) return
      throw error
    }
    throw new Error('expected ' + message)
  }
  const saved = blunt.convert('保留')
  const savedBytes = blunt.convertBytes(utf8.encode('留存'))
  const label = '<kbd>`</kbd> 和 <kbd>`</kbd>'
  for (const [source, expected] of [
    ['', ''],
    ['甲🌏e\u0301\r\n乙', '<p>甲🌏e\u0301\n乙</p>\n'],
    ['*<u>*+*</u>*', '<p><em><u><em>+</em></u></em></p>\n'],
    ['x <u>`</u> <https://a`>', '<p>x <u>`</u> <a href="https://a%60">https://a`</a></p>\n'],
    ['x `<u>` <a^`@b.c>', '<p>x <code>&lt;u&gt;</code> <a href="mailto:a^%60@b.c">a^`@b.c</a></p>\n'],
    ['[甲][r]\n\n[r]: /a "乙"', '<p><a href="/a" title="乙">甲</a></p>\n'],
    ['[' + label + ']\n\n[<kbd>^</kbd> 和 <kbd>^</kbd>]: /shadow\n[' + label + ']: /real',
      '<p><a href="/real">' + label + '</a></p>\n'],
  ]) {
    check(blunt.convert(source), expected)
    check(blunt.convertBytes(utf8.encode(source)), expected)
  }
  fails(() => blunt.convertBytes(Uint8Array.of(97, 0xf0, 0x9f)), 'invalid UTF-8 at byte 1')
  fails(() => blunt.convertBytes(Uint8Array.of(0xff)), 'invalid UTF-8 at byte 0')
  fails(() => blunt.convert('[x](z:z)'), '链接或图片地址超出支持范围')
  fails(() => blunt.convertBytes(utf8.encode('[x](z:z)')), '链接或图片地址超出支持范围')
  check(blunt.convert('恢复'), '<p>恢复</p>\n')
  check(blunt.convertBytes(utf8.encode('恢复')), '<p>恢复</p>\n')
  check(savedBytes, '<p>留存</p>\n')
  check(saved, '<p>保留</p>\n')
}
