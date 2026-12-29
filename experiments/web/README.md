# 原生与浏览器输出对照

[后置定义的局部重算](Revisions.md)对照段落依赖索引和全文解析。

- 完整解析用 markdown 默认 GFM 配置，对照原生与 Chrome 的 HTML 输出。浏览器分段解码后拼回全文，样本见 `serve.mjs`。
- [追加原型](../append/README.md)在浏览器内通过 Wasm 会话消费增量文本，按 UTF-8 字节区间返回事件。[测试](stream.js)遍历双片切分和逐字节输入，独立校验预期事件、闭合时机与定稿前的引用修订。类型声明见 `target/web/blunt_web_check.d.ts`。
- [流式预览](Preview.md)使用 Wasm 稳定边界和加粗事件，记录跨行等待、字素分片及实际 DOM 验收。

## 复现

在本目录使用 Rust 的 `wasm32-unknown-unknown` 目标、与[锁文件](Cargo.lock)匹配的 `wasm-bindgen-cli 0.2.105` 和 Node.js。下列命令和[本机服务](serve.mjs)按各实验的默认 `target` 目录定位原生程序和 Wasm。浏览器打开终端输出的回环地址，完成后用 Ctrl+C 结束服务。

```powershell
cargo build --locked --release
cargo build --locked --lib --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/web target/wasm32-unknown-unknown/release/blunt_web_check.wasm
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown --lib -- -D warnings
node serve.mjs
```

构建后可离线运行本机服务。在浏览器前台打开首页的“核对预览 DOM”，按[预览验收](Preview.md)复核。

复核[流式语义反例](../../docs/Streaming.md)时，分别比较追加前后的 HTML。

```powershell
@("见[文档][id]。","见[文档][id]。`n`n[id]: https://example.org/","名称 | 结果","名称 | 结果`n--- | ---","**加粗","**加粗**") | ForEach-Object { $_ | & .\target\release\native-check.exe }
```

## 首次观察

Windows x64，rustc 1.101.0，wasm-bindgen 0.2.105，Node.js 26.15.1，markdown 1.0.0，Chrome。全文、重组及追加事件检查均通过。

编译目标见 [Rust 文档](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html)，加载方式见 [wasm-bindgen 浏览器示例](https://wasm-bindgen.github.io/wasm-bindgen/examples/without-a-bundler.html)。

## 事件传输

在本机对照页控制台执行 `(await import('/transfer.js')).transfer()`。[试验](transfer.js)逐片核对边界与事件，交替测量每次返回数组和空事件返回空值。预先切好中文分片，计时包含 JS 字符串传入、Wasm 解析、事件传出、边界查询和定稿，排版与绘制另测。

[Chrome 原始数据](transfer.csv)按 run 区分新开页面，step 为 UTF-16 码元数，耗时为 repeats 次合计。逐字输入普通中文时，跳过空数组复制使每批中位耗时分别从 34.8、41.85 毫秒降至 22.35、21.5 毫秒。每片均有事件的混合样本中，收益方向随轮次变化。预览暂用 `push_sparse`，保留 `push` 供后续对照。

## 强调语法对照

[行内会话](src/inline.rs)在追加时返回 UTF-8 稳定边界，读取时取走累积事件，结束时返回余下事件。每项依次记录类型、开闭位置与宽度。类型 0 为合并星号，1 为行内代码，2 为转义。事件可能位于暂存区域，展示仍以稳定边界为准。

[字节分片](../stream/bytes.mjs)验证中断后从原字节位置继续、非法输入整片拒绝、截断结束报错和取消释放。假设直接传入 UTF-8 字节可减少 JS 解码和回传成本，按不同片长与 TextDecoder 流式解码后传字符串对照。两种方式须保持事件与边界一致。

在 `experiments/stream` 执行 `node byte-cost.mjs`。[Node 记录](byte-cost.csv)包含创建会话、传输、解析和取回最终事件。混排段按 16 字节切分，直接传字节与先解码的中位总耗时分别为 0.35、2.26 毫秒，按 4096 字节切分时分别为 0.13、0.11 毫秒。结果限输入已经是 UTF-8 正文字节的场景，已有字符串时直接传字符串。

`pnpm check:pairs` 同时比较行内会话整段、逐码点、边界前移时读取和结束时读取。用 `node inline-cost.mjs` 在 Node 中按码点追加，比较跨端读取频率。若边界或事件随批次改变，或减少调用却无耗时收益，则重新评估。

[本机记录](inline-cost.csv)使用 Node 26.15.1，batch 为 0 时每片读取，其余值表示每隔相应片数检查稳定边界，有进展时读取。结束时取尽剩余事件。mixed 从逐片到 batch 32，总耗时中位数从 2.10 降至 1.51 毫秒，各轮方向一致，返回字节总量相同。outer 最大片段从 16 增至 24592 字节。优先按显示刷新合并读取，需关注集中返回时的主线程开销。计时包含跨端拷贝，事件消费和绘制另测。

完成 Wasm 构建后，在 `experiments/stream` 运行 `pnpm check:pairs`。以未转义的星号为范围，核对[原生轨迹](../emphasis/examples/trace.rs)与 [Wasm](pairs.js) 每个码点后的稳定字节边界、事件数和最终标记，另用 markdown-it 中日韩插件核对行内 HTML。普通事件以开标记起点、闭标记起点及宽度表示。合并事件以整段相配星号的左右起点与总长度表示，按从内向外先粗体再斜体展开。

在本机对照页控制台执行 `(await import('/burst.js')).burst()` 复测[集中闭合](burst.csv)。预建会话后计时到结束事件数组返回，单位微秒，按 repeats 折算。Chrome 中，连续星号形成 65536 层粗体时返回量由 786432 字节降到 12 字节。开标记之间有正文时，两种表示返回量相同。计时排除了 JS 展开与绘制，零值低于计时分辨率。

在 Blunt 根目录使用 [CommonMark 0.31.2](https://github.com/commonmark/commonmark-spec/tree/9103e341a973013013bb1a80e13567007c5cef6f) 的测试工具核对现有 GFM 全文渲染。差异集中在示例 475 至 477，HTML 被转义。比较的是现有库的渲染输出，追加原型另行验证。

```powershell
python -B .tmp/commonmark-spec/test/spec_tests.py --spec .tmp/commonmark-spec/spec.txt -p experiments/web/target/release/native-check.exe --pattern '^Emphasis and strong emphasis$'
```
