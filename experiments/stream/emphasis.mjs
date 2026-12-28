import { deepStrictEqual, equal } from "node:assert/strict"
import { readFileSync } from "node:fs"
import { parser } from "@lezer/markdown"
import { initSync, render, Session } from "../web/target/web/blunt_web_check.js"

initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })

function check(source, html, expected) {
  equal(render(source), html, source)
  const marks = []
  parser.parse(source).iterate({
    enter(node) {
      if (["StrongEmphasis", "Emphasis", "SetextHeading1"].includes(node.name)) {
        marks.push([node.name, node.from, node.to])
      }
    },
  })
  deepStrictEqual(marks, expected, source)
}

const strong = ["StrongEmphasis", 0, 5]
const punctuation = ["StrongEmphasis", 0, 6]
check("**文*", "<p>*<em>文</em></p>", [["Emphasis", 1, 4]])
check("**文**", "<p><strong>文</strong></p>", [strong])
check("**文**字", "<p><strong>文</strong>字</p>", [strong])
check("**文，**", "<p><strong>文，</strong></p>", [punctuation])
check("**文，**。", "<p><strong>文，</strong>。</p>", [punctuation])
check("**文，**字", "<p>**文，**字</p>", [])
check("**文\n字**", "<p><strong>文\n字</strong></p>", [["StrongEmphasis", 0, 7]])
check("**文\n\n字**", "<p>**文</p>\n<p>字**</p>", [])
check("**文**\n=", "<h1><strong>文</strong></h1>", [["SetextHeading1", 0, 7], strong])

const adjacent = [strong, ["Emphasis", 5, 8]]
check("**文***字*", "<p><strong>文</strong><em>字</em></p>", adjacent)
check("**文***字**", "<p><strong>文</strong>*字**</p>", adjacent)

const session = new Session()
deepStrictEqual([...session.push("**文，**")], [1, 2, 8])
equal(session.stable_end(), 10)
deepStrictEqual([...session.push("字")], [])
equal(session.stable_end(), 13)
deepStrictEqual([...session.finish()], [])
