import { readFileSync } from "node:fs"
import MarkdownIt from "markdown-it"

const source = readFileSync(0, "utf8")
if (process.argv.includes("--wasm")) {
  const { initSync, render } = await import("../web/target/web/blunt_web_check.js")
  initSync({ module: readFileSync(new URL("../web/target/web/blunt_web_check_bg.wasm", import.meta.url)) })
  process.stdout.write(render(source))
} else {
  process.stdout.write(new MarkdownIt().render(source))
}
