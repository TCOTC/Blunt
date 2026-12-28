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

## 对照

行内 HTML 试验要求保留标签的名称、边界和嵌套。若代码、转义、属性、未闭合标签、跨段标记产生意外元素，或普通 Markdown 明显变慢，则修改实现。对照独立标签、相邻键帽、交叉强调、中文和表格。

把 [CommonMark 仓库](https://github.com/commonmark/commonmark-spec/tree/9103e341a973013013bb1a80e13567007c5cef6f) 的指定快照放在 Blunt 的 `.tmp/commonmark-spec`。用 `cargo run --locked --release --example corpus -- --verify` 核对[分类记录](corpus.csv)，去掉 `--verify` 可检查新结果。变更分类时逐例检查原因。

- forward 对照样例 Markdown 的渲染结果和样例 HTML。reverse 从样例 HTML 生成 Markdown 后再次渲染。unsupported 表示反向转换报错，rejected 表示正向渲染报错。
- [分类器](examples/corpus.rs)以 exact 表示逐字匹配，dom 表示解析后的节点、属性和文字相同，whitespace 表示折叠普通空白后相同，different 需逐例核对。代码中的空白原样比较。分类只比较片段树，实际呈现受样式影响。
- stable 检查再次反向转换是否得到相同 Markdown。稳定性与内容保真需分别核对。

首轮反向差异主要集中于原始 HTML。保留原始标签、提取可表达的内容或报告损失，需在自定规范中区分场景。正向基线的引用预算依赖当前 pulldown-cmark 的实现，切换解析器时需重测。

## 成本分解

假设反向转换主要花费在 HTML 建树。拆开测量片段建树、从现有树生成 Markdown 与两端整次转换。分别测量常规段落、长纯文本、密集行内格式、列表和代码。若候选优化改变输出或错误，或收益仅出现在单独步骤中，则保留原路径。

[直接写出](src/markdown/simple.rs)只识别完整的小写 p 段落及受限的行内标签。若标签、实体、嵌套或输入预处理超出覆盖范围，则整篇走建树路径。用随机文本、逐位置破坏标记、末尾回退和完整样例核对两条路径的结果与错误。

在本目录执行 `cargo run --locked --release --example cost`，另加 `--features measure-memory` 单独测当前线程分配。Windows x64，rustc 1.101.0。时间按轮用 ns 除以 repeats 后取中位数。render 为正向，parse 含建树和释放，write 使用已建好的树，tree 与 convert 分别为强制建树和自动选择的反向转换。

- [正文计时](writer-time.csv)与[内存](writer-mem.csv)对照 `b3f5e59` 的逐字转义和 `7719005` 的按字节定位后批量写入。64 KiB 中文样本反向转换从约 553 降至 105 微秒，峰值从约 257 降至 129 KiB。分开运行的短样本时延波动较大。
- [进程内轮换计时](cost.csv)与[内存](memory.csv)中，mixed 从 3.89 降至 0.16 毫秒，峰值从约 1.55 MiB 降至 96 KiB。late_nested 在末尾遇到嵌套，回退使各轮进程中位数增加约 2% 至 6%。列表、嵌套和实体样本仍主要走建树路径。合成样本的加速比例取决于输入结构。
