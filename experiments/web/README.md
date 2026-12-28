# 原生与浏览器输出对照

## 目的

验证同一个 Rust 函数能否在本机和浏览器中解析同一段 Markdown，并比较 HTML 字符串。实验使用现有的 markdown 库和默认 GFM 配置。该配置独立于 Ortok 的文档转换规则和 Blunt 待制定的规范。

- Rust 原生程序从标准输入读取 UTF-8 源文，输出 HTML。Node.js 只对固定样本调用原生程序，在本机回环地址提供测试页面、样本、参考输出及 WebAssembly 文件。
- 浏览器通过 JavaScript 调用 Wasm 导出函数，按字符串逐项对照原生结果。每份样本还遍历内部字节边界，使用有状态的 TextDecoder 解码两段数据并在拼接完整后调用解析器。此项验证解码与重组。真正的增量解析需要在每次追加时核对中间状态、更新范围和累计工作量。
- 测试页面以纯文本展示对照结果。前端接口可参考生成的 `target/web/blunt_web_check.d.ts`。

## 复现

在本目录运行，使用已配置的 Rust WebAssembly 目标、与 Cargo.lock 匹配的 wasm-bindgen CLI 及 Node.js。浏览器打开终端输出的本机地址，完成后用 Ctrl+C 结束服务。

```powershell
cargo build --locked --release
cargo build --locked --lib --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/web target/wasm32-unknown-unknown/release/blunt_web_check.wasm
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --lib -- -D warnings
node serve.mjs
```

复核[流式语义反例](../../docs/Streaming.md)时，分别比较追加前后的 HTML。

```powershell
@("见[文档][id]。","见[文档][id]。`n`n[id]: https://example.org/","名称 | 结果","名称 | 结果`n--- | ---","**加粗","**加粗**") | ForEach-Object { $_ | & .\target\release\native-check.exe }
```

## 首次观察

Windows x64，rustc 1.101.0，wasm-bindgen 0.2.105，Node.js 26.15.1，markdown 1.0.0，Chrome。中文与表情、中文标点、任务与嵌套、围栏与换行、表格、后置链接定义和未闭合标记的全文与重组结果均一致。该实验只支持跨端部署可行性和样本输出一致性的结论。

编译目标见 [Rust 文档](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)，加载方式见 [wasm-bindgen 浏览器示例](https://wasm-bindgen.github.io/wasm-bindgen/examples/without-a-bundler.html)。
