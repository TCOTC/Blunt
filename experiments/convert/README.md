# Rust 双向转换

假设可以用规范化的 Markdown 保留 HTML 的可表达结构。首轮以重新渲染的 HTML 为对照，检查可见文字、嵌套格式、链接目标、代码空白和块结构。再往返一次应得到相同 Markdown。不同的标记写法和引用定义可归一，发生内容损失时保留反例。CommonMark 样例只作压力语料。

## 使用

在本目录执行 `cargo test --locked --release`。命令行通过标准输入输出读写 UTF-8。Rust 接口为 `blunt_convert::to_html` 和 `blunt_convert::to_markdown`。

```powershell
'见 **文档**。' | cargo run --locked --release -- to-html
'<p>见 <strong>文档</strong>。</p>' | cargo run --locked --release -- to-markdown
```

[正向基线](src/lib.rs)使用 pulldown-cmark，开启表格和删除线，原始 HTML 按文本转义，代码块末尾统一换行。按当前依赖的引用展开预算做保守检查，另设输出字节上限。链接允许相对地址、HTTP、HTTPS 和 mailto。应用仍需按宿主环境处理不可信内容。

[反向原型](src/markdown.rs)用 html5ever 解析正文片段，自行输出段落、标题、行内格式、链接、图片、列表、引用、代码和带表头的矩形表格。普通空白按行内文本折叠，脚本和样式内容跳过，超出范围的元素可返回错误。引用改写为行内链接。为使中文标点旁的强调可被基线识别，必要时把相邻文字写成字符引用。这些是实验选择，待自研语法验证。

## 对照

把 [CommonMark 仓库](https://github.com/commonmark/commonmark-spec/tree/9103e341a973013013bb1a80e13567007c5cef6f) 的指定快照放在 Blunt 的 `.tmp/commonmark-spec`。用 `cargo run --locked --release --example corpus -- --verify` 核对[分类记录](corpus.csv)，去掉 `--verify` 可检查新结果。变更分类时逐例检查原因。

- forward 对照样例 Markdown 的渲染结果和样例 HTML。reverse 从样例 HTML 生成 Markdown 后再次渲染。unsupported 表示反向转换报错，rejected 表示正向渲染报错。
- [分类器](examples/corpus.rs)以 exact 表示逐字匹配，dom 表示解析后的节点、属性和文字相同，whitespace 表示折叠普通空白后相同，different 需逐例核对。代码中的空白原样比较。分类只比较片段树，实际呈现受样式影响。
- stable 检查再次反向转换是否得到相同 Markdown。稳定性与内容保真需分别核对。

首轮反向差异主要集中于原始 HTML。保留原始标签、提取可表达的内容或报告损失，需在自定规范中区分场景。正向基线的引用预算依赖当前 pulldown-cmark 的实现，切换解析器时需重测。

## 成本分解

假设反向转换主要花费在 HTML 建树。拆开测量片段建树、从现有树生成 Markdown 与两端整次转换。分别测量常规段落、长纯文本、密集行内格式、列表和代码。若候选优化改变输出或错误，或收益仅出现在单独步骤中，则保留原路径。
