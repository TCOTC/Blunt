import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { createServer } from "node:http"
import { fileURLToPath } from "node:url"

const executable = process.platform === "win32" ? "native-check.exe" : "native-check"
const native = fileURLToPath(new URL("./target/release/" + executable, import.meta.url))
const samples = [
  ["中文与表情", "今天**出发**🌏，明天到达。"],
  ["中文标点", "这是一段**加粗，**文字"],
  ["任务与嵌套", "- [x] 完成\n  - 子项\n- [ ] 待办"],
  ["围栏与换行", "```rs\r\nlet a = 1;\r\n```"],
  ["表格", "| 名称 | 值 |\n| --- | ---: |\n| 甲 | 3 |"],
  ["后置链接定义", "见[文档][id]。\n\n[id]: https://example.org/"],
  ["未闭合标记", "未完成 **粗体"],
]

const fixtures = samples.map(([name, source]) => ({
  name, source, expected: execFileSync(native, { input: source, encoding: "utf8" }),
}))

const preview = readFileSync(new URL("../preview/index.html", import.meta.url), "utf8")
const checks = readFileSync(new URL("./preview-dom.js", import.meta.url), "utf8")
const scripts = [...preview.matchAll(/<script type="module">([\s\S]*?)<\/script>/g)]
if (scripts.length !== 1) throw new Error("请核对预览页模块入口")
const testPage = preview.replace(scripts[0][0], () => `<script type="module">
const result = document.createElement("output")
result.id = "preview-result"
result.textContent = "正在核对预览 DOM"
document.querySelector(".controls").append(result)
try {
${scripts[0][1]}
${checks}
} catch (error) {
  result.textContent = "失败 · " + (error.message ?? error)
}
</script>`)

const files = new Map([
  ["/preview", ["text/html; charset=utf-8", preview]],
  ["/preview?check", ["text/html; charset=utf-8", testPage]],
  ["/cases.json", ["application/json", JSON.stringify(fixtures)]],
])
for (const [path, mime] of [
  ["index.html", "text/html; charset=utf-8"],
  ["stream.js", "text/javascript"],
  ["preview.js", "text/javascript"],
  ["revisions.js", "text/javascript"],
  ["display.js", "text/javascript"],
  ["pairs.js", "text/javascript"],
  ["burst.js", "text/javascript"],
  ["transfer.js", "text/javascript"],
  ["target/web/blunt_web_check.js", "text/javascript"],
  ["target/web/blunt_web_check_bg.wasm", "application/wasm"],
]) {
  const route = path === "index.html" ? "/" : "/" + path
  files.set(route, [mime, readFileSync(new URL(path, import.meta.url))])
}

const server = createServer((request, response) => {
  const file = files.get(request.url)
  if (!file) return response.writeHead(404).end()
  response.writeHead(200, { "Content-Type": file[0], "Cache-Control": "no-store" })
  response.end(file[1])
})
server.listen(0, "127.0.0.1", () => {
  console.log("http://127.0.0.1:" + server.address().port)
})
