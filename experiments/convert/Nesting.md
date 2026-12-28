# 行内嵌套

问题是允许标签内排版时，能否同时保留局部格式、独立按键和嵌套顺序。只要出现跨元素配对、字面内容变成语法或往返改变结构，就需修正方案。

## 对照

[原始 Markdown](https://daringfireball.net/projects/markdown/syntax#html)允许行内 HTML 中使用 Markdown。[CommonMark](https://spec.commonmark.org/0.31.2/#raw-html)分别识别标签，独占一行的起始标签还可能触发 [HTML 块](https://spec.commonmark.org/0.31.2/#html-blocks)。[实测记录](research/outputs.jsonl)按相同的输出分组，仅归一换行和首尾空白。结果是转换器的 HTML，网站过滤和浏览器纠错另计。

- cmark、pulldown-cmark、markdown-it、Lute、Pandoc 等在允许输出 HTML 时，`<kbd>Ctrl + **C**</kbd>` 仅加粗 C，`**<kbd>Ctrl</kbd>**` 在键帽外生成 strong。默认配置下 markdown-it 会转义标签，cmark 会省略标签，两者仍解析星号。
- [kramdown](https://github.com/gettalong/kramdown/blob/REL_2_6_1/lib/kramdown/parser/html.rb)按内容类型区分。默认解析 sup、sub 中的标记，kbd、samp、var 内保留星号。关闭 `parse_span_html` 后，sup 中的星号也保留。
- [Lute](https://github.com/88250/lute/blob/v1.7.8/parse/inline_html.go) 的 lute 为默认配置，protyle 开启所见即所得，textmark 另开 HTMLTag2TextMark。最后一种配置把 kbd 和 sup 转为带类型的 span，内部星号保留，外部仍可加粗。[思源标准导入](https://github.com/siyuan-note/siyuan/blob/master/kernel/model/import.go)另走 NewStdLute。客户端呈现需单测。
- `<kbd>*</kbd> 或 <kbd>*</kbd>` 在 cmark、markdown-it、Lute 普通模式会生成 `<kbd><em></kbd> 或 <kbd></em></kbd>`。markdown2 保留星号，但反引号和链接仍跨界。kramdown 对 sup 能隔离星号、方括号，反引号仍会吞入标签。见 stars、ticks、brackets 与 sup 系列。
- `前**<kbd>Ctrl</kbd>**后` 在 cmark、pulldown-cmark 保留星号，Python-Markdown、kramdown 和 Pandoc markdown 模式加粗。中文紧邻标点需独立测试。

## Blunt 默认规则

- Markdown 输入中，识别的成对行内标签允许行内语法。外层可包住完整子元素，标记只与同一父元素内的标记配对。标签内外顺序保留。字面星号可转义，反引号代码保留内容。HTML 导入按文本节点原义转义星号。
- 代码、链接与图片独立约束。代码内保留源码，链接文字可排版，禁止生成嵌套链接，图片说明提取纯文本。引用定义可来自段外，引用的方括号仍需在同一范围内闭合。

## 验证

- [组合测试](tests/relations.rs)覆盖有序嵌套、相邻元素和往返。[边界测试](tests/inline.rs)覆盖错配、中文、属性、跨段和前后置引用。
- [事件处理](src/inline.rs)按父元素判定格式、链接与图片。标签被代码吞入时，[反引号试验](src/inline/ticks.rs)在块内按作用域和串长反查闭合位置。原型转义冲突标记后在预算内重试，超出预算返回错误。存在引用定义时沿用全篇解析，其他场景保留首个尖括号所在顶层块之前的输出。
- [计时](scopes.csv)中 before 对应 `c987d3a`，after 启用前文复用，replay 在同版把 `split` 固定为假。按进程轮换顺序，记录[合成样本](examples/scopes.rs)各进程预热后的单次纳秒中位数。在本机 late 的进程中位数从 replay 的 3.60 毫秒降至 after 的 1.42 毫秒。mixed 较 before 略慢，波动范围重叠。ticks、links 在 before 输出有误，after 仍需额外解析，密集冲突待优化。

## 复现

Windows 上按[分隔符实验](../stream/Delimiters.md)构建 [cmark](https://github.com/commonmark/cmark/tree/67e04302ad37a169f76fc2460ad54ccf6577f85f)。在仓库根目录运行 `./experiments/convert/research/prepare.ps1` 和 `python -B experiments/convert/research/probe.py`。依赖版本见[准备脚本](research/prepare.ps1)与[Rust 清单](research/engines.toml)。仅用固定样例测试允许原始 HTML 的配置。复测输出保存在 `.tmp/inline-lab/outputs.jsonl`。

性能复测在各版本的转换实验目录使用同一份 `examples/scopes.rs`，执行 `cargo run --release --locked --example scopes`，按计时文件中的进程顺序交替运行。
