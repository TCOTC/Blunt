# Rust 双向转换

假设可以用规范化的 Markdown 保留 HTML 的可表达结构。首轮以重新渲染的 HTML 为对照，检查可见文字、嵌套格式、链接目标、代码空白和块结构。再往返一次应得到相同 Markdown。不同的标记写法和引用定义可归一，发生内容损失时保留反例。CommonMark 样例只作压力语料。

## 使用

在本目录执行 `cargo test --locked --release`。命令行通过标准输入输出读写 UTF-8。Rust 接口为 `blunt_convert::to_html` 和 `blunt_convert::to_markdown`。

```powershell
'见 **文档**。' | cargo run --locked --release -- to-html
'<p>见 <strong>文档</strong>。</p>' | cargo run --locked --release -- to-markdown
```

[正向基线](src/lib.rs)使用 pulldown-cmark，开启表格和删除线。[行内嵌套试验](Nesting.md)保留支持范围内的无属性配对标签，其余原始 HTML 按文本转义。代码块末尾统一换行。按当前依赖的引用展开预算做保守检查，另设输出字节上限。链接允许相对地址、HTTP、HTTPS 和 mailto。应用仍需按宿主环境处理不可信内容。

[反向原型](src/markdown.rs)用 html5ever 解析正文片段，自行输出段落、标题、行内格式、链接、图片、列表、引用、代码和带表头的矩形表格。普通空白按行内文本折叠，脚本和样式内容跳过，超出范围的元素可返回错误。引用改写为行内链接。为使中文标点旁的强调可被基线识别，必要时把相邻文字写成字符引用。这些是实验选择，待自研语法验证。

`code` 和 `pre` 中的字面量 `&lt;img src=x&gt;` 保留为代码。实际的 `img` 元素带有 `src` 时，Markdown 代码无法同时表达图片与代码格式，整次导入返回 `Unsupported("img")`。这也适用于[Lute 的导入样例](https://github.com/88250/lute/blob/56b87cda10fb394981849aa8de19b8491aea62b4/test/h2m_test.go#L81)中复制按钮图片放在 `pre` 内部的高亮片段。参见[导入等价测试](tests/import_equivalence.rs)。

## 对照

[配对试验](Paired.md)在同一进程比较不同实现的时间和分配。[跨解析器对照](../compare/README.md)按运行时和交付结果比较，单列格式、错误与结构差异。[局部编辑](Edits.md)逐步核对全文、单段和相邻段合并的输出及重算范围。

行内 HTML 试验要求保留标签的名称、边界和嵌套。若代码、转义、属性、未闭合标签、跨段标记产生意外元素，或普通 Markdown 明显变慢，则修改实现。对照独立标签、相邻键帽、交叉强调、中文和表格。

把 [CommonMark 仓库](https://github.com/commonmark/commonmark-spec/tree/9103e341a973013013bb1a80e13567007c5cef6f) 的指定快照放在 Blunt 的 `.tmp/commonmark-spec`。用 `cargo run --locked --release --example corpus -- --verify` 核对[分类记录](corpus.csv)，去掉 `--verify` 可检查新结果。变更分类时逐例检查原因。

- forward 对照样例 Markdown 的渲染结果和样例 HTML。reverse 从样例 HTML 生成 Markdown 后再次渲染。unsupported 表示反向转换报错，rejected 表示正向渲染报错。
- [分类器](examples/corpus.rs)以 exact 表示逐字匹配，dom 表示解析后的节点、属性和文字相同，whitespace 表示折叠普通空白后相同，different 需逐例核对。代码中的空白原样比较。分类只比较片段树，实际呈现受样式影响。
- stable 检查再次反向转换是否得到相同 Markdown。稳定性与内容保真需分别核对。

首轮反向差异主要集中于原始 HTML。保留原始标签、提取可表达的内容或报告损失，需在自定规范中区分场景。允许无属性 del 后，`<del>*foo*</del>` 的正向结果与语料逐字一致。正向基线的引用预算依赖当前 pulldown-cmark 的实现，切换解析器时需重测。

## 导入保真

常规内容优先写成 Markdown。空标记、相邻或嵌套分隔符冲突、代码内换行等情况可回退到无属性的 em、strong、del、code 或 br。文字和属性按上下文转义，代码与说明中的回车换行归一为 LF。含块结构的链接文字报告不支持。见[边界测试](tests/fidelity.rs)。

运行 `cargo run --locked --release --example import_study -- --verify`。[导入对照](examples/import_study.rs)分别核对文字、属性、元素层次及文字中的格式边界，再核对重复导入与强制建树路径。br 后渲染器补入的换行单独处理。用相同判定复测时，主要修正集中在相邻代码、组合格式、表格和段尾换行。固定样本通过只说明这些输入满足预期。

[分组结果](verification.csv)的 initial 为 `6baac73` 基础上已有的未提交原型，包含显式行内格式、代码实体预处理与 br 识别。final 为本轮修正。labels 统计[链接与图片对照](examples/labels.rs)的渲染差异，import 统计任一导入检查失败的样本。两组均纳入仓库根目录的 `./experiments/check.ps1 -RustOnly`。

[同父反引号](Ticks.md)与[跨元素强调](Styles.md)分别提供局部语法的独立对照。根目录 `./experiments/check.ps1 -RustOnly -References` 会同时检查这些分组、引用、导入和规范语料。生成样本与记录不符时，先复核样例及预期输出，再更新分组记录。

[块与容器](Blocks.md)记录列表、引用、标题及围栏的处理。[真实文档](Documents.md)说明固定原文的多轮重放、空白差异与 IPv6 主机处理。真实文档重放依赖本机冻结语料，单独执行。[事件队列](Events.md)提供只测分配的命令。

## 成本分解

假设反向转换主要花费在 HTML 建树。拆开测量片段建树、从现有树生成 Markdown 与两端整次转换。分别测量常规段落、长纯文本、密集行内格式、列表和代码。若候选优化改变输出或错误，或收益仅出现在单独步骤中，则保留原路径。

[HTML 直接导入](src/markdown/simple.rs)覆盖常见段落、标题、列表、表格、引用和代码块，与建树路径共用 Markdown 写入逻辑。识别范围和整篇回退条件见[块与容器](Blocks.md)。用随机文本、逐位置破坏标记、末尾回退和完整样例核对两条路径的结果与错误。

[Markdown 直接写出](Paragraphs.md)在整篇满足受限语法时跳过通用解析。用[配对试验](Paired.md)比较启用前后的全程耗时与分配，用[跨解析器对照](../compare/README.md)核对相同输入的输出、吞吐和单次延迟。

在本目录执行 `cargo run --locked --release --example cost`，另加 `--features measure-memory` 单独测当前线程分配。Windows x64，rustc 1.101.0。时间按轮用 ns 除以 repeats 后取中位数。render 为正向，parse 含建树和释放，write 使用已建好的树，tree 与 convert 分别为强制建树和自动选择的反向转换。

- [正文计时](writer-time.csv)与[内存](writer-mem.csv)对照 `b3f5e59` 的逐字转义和 `7719005` 的按字节定位后批量写入。64 KiB 中文样本反向转换从约 553 降至 105 微秒，峰值从约 257 降至 129 KiB。分开运行的短样本时延波动较大。
- [进程内轮换计时](cost.csv)与[内存](memory.csv)记录直接写出仅覆盖小写 `p` 段落及受限行内标签时的结果。当时 mixed 从 3.89 降至 0.16 毫秒，峰值从约 1.55 MiB 降至 96 KiB。late_nested 在末尾遇到嵌套，回退使各轮进程中位数增加约 2% 至 6%。列表、嵌套和实体样本当时主要走建树路径。覆盖范围扩大后的成本需另行测量。
