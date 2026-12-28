import { deepStrictEqual, equal } from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import MarkdownIt from "markdown-it"
import cjkFriendly from "markdown-it-cjk-friendly"
import { initSync } from "../web/target/web/blunt_web_check.js"
import { trace, verifyPairs } from "../web/pairs.js"

initSync({module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm",import.meta.url))})
verifyPairs()
const md = new MarkdownIt("commonmark").use(cjkFriendly)
const executable = process.platform === "win32" ? "trace.exe" : "trace"
const native = fileURLToPath(new URL("../emphasis/target/release/examples/" + executable, import.meta.url))

function html(source, marks) {
  const tokens = []
  for (let i = 0; i < marks.length; i += 3) {
    const width = marks[i+2]
    const tag = width === 1 ? "em" : "strong"
    tokens.push([marks[i],width,"<" + tag + ">"],[marks[i+1],width,"</" + tag + ">"])
  }
  tokens.sort((a,b) => a[0] - b[0])
  const bytes = Buffer.from(source)
  let output = ""
  let at = 0
  for (const [index,width,tag] of tokens) {
    equal(bytes.toString("utf8",index,index+width),"*".repeat(width))
    output += bytes.toString("utf8",at,index) + tag
    at = index + width
  }
  return output + bytes.toString("utf8",at)
}

const neighbors = [""," ","x","!","中","，","”","🙂","𠮷","あ","한","ﾊ","㊗","　","中\u{E0100}","”\ufe01","!\ufe0e","a\ufe00","字\ufe0f","\ufe01"]
const inputs = []
for (const left of neighbors) for (const right of neighbors) {
  for (const open of ["*","**","***","****"]) for (const close of ["*","**","***","****"]) {
    inputs.push("前" + left + open + right + "文" + left + close + right + "后")
  }
}
let seed = 1
const tokens = [...neighbors,"*","**","***","****","*****","*", "**","*"]
for (let i = 0; i < 4096; i++) {
  let source = "文"
  for (let j = 0; j < 24; j++) {
    seed = (Math.imul(seed,1664525) + 1013904223) >>> 0
    source += tokens[(seed >>> 16) % tokens.length]
  }
  inputs.push(source + "字")
}

const lines = execFileSync(native,[],{
  input: inputs.join("\0"), encoding: "utf8", maxBuffer: 32 * 1024 * 1024,
}).trimEnd().split(/\r?\n/)
equal(lines.length,inputs.length)
for (const [i,source] of inputs.entries()) {
  const [boundaries,marks] = lines[i].split("|").map(part => part.trim() ? part.trim().split(/[ ,]/).map(Number) : [])
  const full = trace([source],true)
  deepStrictEqual(full.marks,marks,source)
  for (const grouped of [true,false]) {
    deepStrictEqual(trace(source,grouped),{boundaries,marks},source)
  }
  equal(html(source,marks),md.renderInline(source),source)
}
console.log(inputs.length + " native, Wasm and markdown-it CJK cases matched")
