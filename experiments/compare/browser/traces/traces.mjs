const utf8 = new TextEncoder()
const size = s => utf8.encode(s).length
const p = text => '<p>' + text + '</p>\n'
const gap = '无关🌏e\u0301。'

export function expand(parts) {
  return parts.map(([n, s]) => s.repeat(n)).join('')
}

export function traces(distance = 64) {
  if (!Number.isSafeInteger(distance) || distance < 1) throw new Error('positive paragraph count required')
  const block = gap + '\n\n'
  const middle = block.repeat(distance)
  const unchanged = p(gap).repeat(distance)
  const cases = []

  function pack(text, unit) {
    return text.split(unit.repeat(distance)).flatMap((s, i) =>
      i === 0 ? [[1, s]] : [[distance, unit], [1, s]])
  }

  function start(name, md, html) {
    const steps = []
    const history = []
    cases.push({ name, initial: pack(md, block), eof: pack(html, p(gap)), steps })

    function splice(id, at, remove, insert, expected, extra = {}) {
      if (at < 0 || at > md.length || md.slice(at, at + remove.length) !== remove) throw new Error(id)
      const byte = size(md.slice(0, at))
      const step = {
        id, utf8: [byte, byte + size(remove)], utf16: [at, at + remove.length],
        remove, insert, caret: [byte + size(insert), at + insert.length],
        eof: pack(expected, p(gap)), ...extra,
      }
      if (!step.undo) history.push({ id, at, remove, insert, html })
      steps.push(step)
      md = md.slice(0, at) + insert + md.slice(at + remove.length)
      html = expected
    }

    return {
      append(id, insert, expected, cuts, preview) {
        splice(id, md.length, '', insert, expected, { ends: [...cuts, size(insert)], preview })
      },
      edit(id, before, after, expected) {
        const at = md.lastIndexOf(before)
        if (at < 0) throw new Error(id)
        let prefix = 0
        while (prefix < before.length && before[prefix] === after[prefix]) prefix++
        let suffix = 0
        while (suffix < Math.min(before.length, after.length) - prefix &&
          before.at(-1 - suffix) === after.at(-1 - suffix)) suffix++
        splice(id, at + prefix, before.slice(prefix, before.length - suffix),
          after.slice(prefix, after.length - suffix), expected)
      },
      undo() {
        const prev = history.pop()
        splice('undo-' + prev.id, prev.at, prev.insert, prev.remove, prev.html, { undo: prev.id })
      },
    }
  }

  const lead = '甲🌏e\u0301'
  const done = p(lead + ' <strong>键盘</strong>')
  const plain = p('[题][id] 后')
  const a = start('stream-definition', '', '')
  a.append('split-unicode', lead, p(lead), [1, 3, 4, 6, 7, 8, 9], 'text')
  a.append('open', ' **键', p(lead + ' **键'), [2, 3, 4], 'hold-delimiter')
  a.append('close', '盘**', done, [1, 3, 4], 'pair')
  a.append('show-literal', '\r\n\r\n[题][id] 后', done + plain, [1, 3, 6, 10], 'visible-reference')
  const provisional = done + p('<a href="/do">题</a> 后')
  const resolved = done + p('<a href="/doc" title="标🌏">题</a> 后')
  a.append('partial-definition', '\r\n\r\n[id]: /do', provisional, [1, 3, 9], 'definition-pending')
  a.append('title', 'c "标🌏"\r\n', resolved, [4, 7, 9, 12], 'definition-complete')
  const alternate = start('committed-definition', lead + ' **键盘**\r\n\r\n[题][id] 后\r\n\r\n[id]: /do\r\n', provisional)
  alternate.edit('extend-target', '/do', '/doc "标🌏"', resolved)

  const lead2 = '前👩‍💻e\u0301 '
  const b = start('middle-ime', middle + lead2 + '**中 收尾\n\n' + middle,
    unchanged + p(lead2 + '**中 收尾') + unchanged)
  b.edit('commit', '中', '输入法', unchanged + p(lead2 + '**输入法 收尾') + unchanged)
  b.edit('finish', '法', '法**', unchanged + p(lead2 + '<strong>输入法</strong> 收尾') + unchanged)
  b.undo()
  b.undo()

  const use = '[甲][Straße]，![乙][strasse]。'
  const bound = (url, title) => p('<a href="' + url + '" title="' + title + '">甲</a>，' +
    '<img src="' + url + '" alt="乙" title="' + title + '" />。') + unchanged
  const c = start('shadowed-definition', use + '\n\n' + middle + '[Straße]: /a "甲"\n[STRASSE]: /b "乙"\n', bound('/a', '甲'))
  c.edit('inactive-target', '/b', '/c', bound('/a', '甲'))
  c.edit('equal-length', '/a', '/x', bound('/x', '甲'))
  c.edit('promote-backup', 'Straße', 'gone', bound('/c', '乙'))
  c.edit('lose-backup', 'STRASSE', 'other', p(use) + unchanged)
  c.undo()
  c.undo()

  const fence = '```\n示例\n```\n\n[r]: /ok\n'
  const d = start('fence-invalidates-earlier-reference', '[远][r]\n\n' + middle + fence,
    p('<a href="/ok">远</a>') + unchanged + '<pre><code>示例\n</code></pre>\n')
  const hidden = url => p('[远][r]') + unchanged + '<pre><code>示例\n``\n\n[r]: ' + url + '\n</code></pre>\n'
  d.edit('open-fence', '`', '', hidden('/ok'))
  d.edit('hidden-target', '/ok', '/no', hidden('/no'))
  d.undo()
  d.undo()

  const key = '`<u>`</u>`'
  const alias = '`<u>^</u>`'
  const code = '<code>&lt;u&gt;`&lt;/u&gt;</code>'
  const e = start('masked-reference', '[' + key + ']\n\n' + middle +
    '[' + alias + ']: /shadow\n[' + key + ']: /real\n',
    p('<a href="/real">' + code + '</a>') + unchanged)
  e.edit('real-becomes-alias', key, alias, p('[' + code + ']') + unchanged)
  e.undo()

  const br = p('<br />\n<strong>跨行正文</strong>')
  const f = start('break-context', '<br', p('&lt;br'))
  f.append('complete', '>\r\n**跨行正文**\r\n', br, [1, 2, 6], 'break')
  f.edit('inside-fence', '<br>', '~~~\nx\n<br>', '<pre><code>x\n&lt;br&gt;\n**跨行正文**\n</code></pre>\n')
  f.edit('close-before-break', 'x\n<br>', 'x\n~~~\n<br>', '<pre><code>x\n</code></pre>\n' + br)
  f.undo()
  f.undo()

  const list = p('序') + '<ul>\n'
  const tight = list + '<li>甲\n续</li>\n' + '<li>乙</li>\n'.repeat(distance)
  const loose = list + '<li>\n<p>甲\n续</p>\n</li>\n' + '<li>\n<p>乙</p>\n</li>\n'.repeat(distance)
  const g = start('wide-list-tail', '序\r\n\r\n*   甲\r\n    续\r\n' + '*   乙\r\n'.repeat(distance), tight + '</ul>\n')
  g.append('blank', '\r\n', tight + '</ul>\n', [1], 'pending-item')
  g.append('next-item', '*   丙', loose + '<li>\n<p>丙</p>\n</li>\n</ul>\n', [1, 4, 5], 'loose')
  g.edit('remove-blank', '\r\n\r\n*   丙', '\r\n*   丙', tight + '<li>丙</li>\n</ul>\n')
  g.undo()

  const route = id => p(`<a href="https://example.org/${id}"><code>甲</code></a>、<a href="https://example.org/b">乙</a>`)
  const h = start('ascii-reference-shadow',
    '[`甲`][Id]、[乙][b]\n\n[id]: https://example.org/a\n[B]: https://example.org/b\n[ID]: https://example.org/c\n', route('a'))
  h.edit('promote-backup', 'id', 'go', route('c'))
  h.undo()

  return { distance, cases, sameEnd: ['stream-definition', 'committed-definition'] }
}
