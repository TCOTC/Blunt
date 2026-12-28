import fs from 'node:fs'
import MarkdownIt from 'markdown-it'
import { marked } from 'marked'
import { micromark } from 'micromark'
import showdown from 'showdown'

const inputs = JSON.parse(fs.readFileSync(0, 'utf8'))
const renderers = {
  'markdown-it': s => new MarkdownIt().render(s),
  'markdown-it-html': s => new MarkdownIt({ html: true }).render(s),
  marked: s => marked.parse(s),
  micromark: s => micromark(s),
  'micromark-html': s => micromark(s, { allowDangerousHtml: true }),
  showdown: s => new showdown.Converter().makeHtml(s),
}

const results = {}
for (const [name, render] of Object.entries(renderers)) {
  results[name] = inputs.map(render)
}
process.stdout.write(JSON.stringify(results))
