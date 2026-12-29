import { execFileSync } from "node:child_process"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { join } from "node:path"

const root = fileURLToPath(new URL("../../../", import.meta.url))
const ortok = join(root, "../Ortok")
const lab = join(root, ".tmp/ortok-lab")
const revision = "281160de5b504c4b246669472de31fd2b4b61984"
const marker = join(lab,".blunt-lab")
if (existsSync(lab) && (!existsSync(marker) || readFileSync(marker,"utf8") !== revision)) {
  throw new Error("实验目录已占用")
}
mkdirSync(lab,{recursive:true})
writeFileSync(marker,revision)
const snapshot = execFileSync("git", ["-C",ortok,"archive",revision,"Cargo.toml","crates/notes"],{maxBuffer: 16*1024*1024})
execFileSync("tar",["-xf","-"],{cwd:lab,input:snapshot})

const read = name => readFileSync(join(lab,name),"utf8").replaceAll("\r\n","\n")
const source = name => readFileSync(new URL(name,import.meta.url),"utf8").replaceAll("\r\n","\n")
const write = (name,text) => writeFileSync(join(lab,name),text)
function patch(path, pairs) {
  let text = read(path)
  for (const [before,after] of pairs) {
    if (text.split(before).length !== 2) throw new Error("插桩位置不唯一 " + before)
    text = text.replace(before,after)
  }
  write(path,text)
}

const workspace = read("Cargo.toml")
const config = workspace.slice(workspace.indexOf("[workspace.package]"),workspace.indexOf("[patch.crates-io]"))
  .replace(/^gpui.*\n/gm,"")
const manifest = source("../Cargo.toml").replace("../../../Ortok/crates/notes","crates/notes")
  .replace("../append","../../experiments/append")
  .replace("../convert","../../experiments/convert")
  .replace("../emphasis","../../experiments/emphasis")
const compose = process.argv.includes("--compose")
const example = compose ? '\n[[example]]\nname = "compose"\npath = "compare/compose.rs"\n' : ""
write("Cargo.toml", manifest + example + '\n[workspace]\nmembers = ["crates/notes"]\nresolver = "3"\n\n' + config)
if (compose) {
  mkdirSync(join(lab,"compare"),{recursive:true})
  write("compare/compose.rs",source("compose.rs"))
}
write("Cargo.lock",source("../Cargo.lock"))
mkdirSync(join(lab,"examples/support"),{recursive:true})
mkdirSync(join(lab,"tests"),{recursive:true})
write("examples/support/mod.rs",source("../examples/support/mod.rs"))
write("examples/profile.rs",source("profile.rs"))
write("examples/memory.rs",source("memory.rs"))
write("tests/check.rs",source("check.rs"))
write("crates/notes/src/document/transfer/probe.rs",source("probe.rs"))
patch("crates/notes/src/document/transfer.rs",[
  ["mod file;", "mod file;\npub mod probe;"],
  ["append_delta(target, self.content.iter().map(Run::delta).collect())", "probe::write_fragment(self, target)"],
])
patch("crates/notes/src/document.rs",[
  ["let result = edit(&transaction);", "let clock = std::time::Instant::now();\n        let result = edit(&transaction);\n        transfer::probe::record(1, clock);"],
  ["self.changed = match &change {", "let clock = std::time::Instant::now();\n                self.changed = match &change {"],
  ["            }\n            self.validate(after)?;", "                transfer::probe::record(2, clock);\n            }\n            self.validate(after)?;"],
  ["self.doc.commit();\n        self.revision += 1;", "let clock = std::time::Instant::now();\n        self.doc.commit();\n        transfer::probe::record(3, clock);\n        self.revision += 1;"],
])
