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
- [事件处理](src/inline.rs)在每个行内范围内配对标签。[强调与删除线](Styles.md)按父标签、链接和图片重建发生冲突的局部标记。修复时保留相邻字符类别、续行和表格边界。
- [显式代码](src/inline/literal.rs)按原文字节范围合并事件，处理实体与表格分隔符。语法跨界时等长屏蔽干扰标记，再从原文取值。[块与容器](Blocks.md)说明了续行前缀、紧列表与独行换行标签的处理。
- [同父反引号配对](Ticks.md)沿用[独立实验](../scope-pair/README.md)中跳过完整子元素的思路，结合实际代码事件复核同名标签与兄弟边界。局部代码与完整标签存在多种解释时，以明确的回归用例记录取舍。

## 引用恢复

[方括号](src/inline/labels.rs)按父元素分栈。孤立方括号在重试时写成字符引用，关联的闭括号也需检查，避免截断外层图片。若完整引用名以已打开元素的结束标签开头，先释放该标签，再按新的父子关系确定其余方括号的归属。例如 `<u>[1][</u>]` 可保留元素内的快捷引用，后续标签仍独立配对。

等长屏蔽可能使引用名恰好等于另一条定义。对未命中的引用和已经命中临时名称的引用，均按原始拼写查询。能逐字定位的名称直接借用源码切片，其余按屏蔽字符的位置恢复，再沿用依赖的空白规范化与 Unicode 大小写折叠。只命中临时名称时，将相关方括号作为正文处理。恢复成功的改名引用使用底层的 `Unknown` 类型。重放中名称保持原样的引用沿用原类型，继续检查跨元素冲突。

## 重试与段首

[重试](src/inline/retry.rs)在方括号改写后重新判断反引号和显式代码的范围。保留旧屏蔽会漏掉重新出现的配对，甚至把真实地址错误变成正文。遇到冲突先撤回本轮输出和额度，重新收集需要处理的范围。达到轮次上限且仍有冲突时返回 `AmbiguousInline`。反例可用嵌套方括号构造，每次解除一组临时快捷引用后露出下一组。

段首 `[a<u>]</u>]: /fake` 的内层右括号写成 `&#93;` 后，正文可能变成引用定义。即使已有同名定义，正文也会消失。显式代码中的改写还可能把下一行变成前一个定义的标题。按 `\n\n` 粗分后，若同一片段兼有改写和 `]:`，再比较改写前可见的候选段首与改写后的事件范围。仅在被吞掉的段首前插入 `&#32;`，同步调整原文副本、屏蔽串与事件位置。过滤时核对位置、源码和空格事件，保留作者写入的同名实体。见[段首和错误顺序用例](tests/definition_replay.rs)。

## 引用额度

按本轮输入跟踪底层解析器展开的地址和标题，按去掉占位前缀的文本跟踪恢复后的展开量。[渲染](src/lib.rs)另按原文总长限制实际交付的引用。当前地址先校验再扣费。先前真实引用已用尽额度时，后续错误地址不能覆盖 `Expansion`。

临时名称命中长标题时，可能提前耗尽解析额度。[引用恢复](src/inline/labels.rs)可在本轮输入前加空目标定义重放，核对定义名、目标、标题和来源范围，再把事件位置移回正文。底层可能在交付事件前解析同段的后续引用。占位期间，缺失引用回调只确认原名存在并返回空值，真实目标和标题在链接或图片开始事件上恢复。触及额度的当前引用仍需交付。继续遍历时保留原名判定，以识别显式代码的结束位置和后续代码段。若省略原名判定，先前的临时地址错误可能使后面的真实引用被当成临时别名转义，漏报 `Destination`。

每轮按需建立原始定义索引，同轮最多追加一次占位重放。成本还取决于实际查找的引用名字节数、临时名称规范化和段首保护所需的解析。见[引用名与额度](tests/projected_refs.rs)和[显式代码中的引用](tests/literal_refs.rs)。

## 处理成本

存在引用定义时沿用全篇解析，其他场景保留首个尖括号所在顶层块之前的输出。[事件队列](Events.md)记录了分配对照。旧快照的计时仅用于选择候选，当前路径按[配对试验](Paired.md)复测。

- [计时](scopes.csv)中 before 对应 `c987d3a`，after 启用前文复用，replay 在同版把 `split` 固定为假。按进程轮换顺序，记录[合成样本](examples/scopes.rs)各进程预热后的单次纳秒中位数。历史试验中 late 的进程中位数从 replay 的 3.60 毫秒降至 after 的 1.42 毫秒。mixed 较 before 略慢，波动范围重叠。ticks、links 在 before 输出有误，after 仍需额外解析，密集冲突待优化。

## 复现

在本目录执行 `cargo run --locked --release --example labels`。用独立预期检查孤立片段，再组合相邻元素、兄弟元素、外层链接与图片，分别在定义前置、后置和省略时核对。[回归用例](tests/links.rs)另测引用名冲突、自动链接和图片说明。[显式代码用例](tests/literal.rs)核对引用地址、表格、相邻语法及紧列表边界。

Windows 上按[分隔符实验](../stream/Delimiters.md)构建 [cmark](https://github.com/commonmark/cmark/tree/67e04302ad37a169f76fc2460ad54ccf6577f85f)。在仓库根目录运行 `./experiments/convert/research/prepare.ps1` 和 `python -B experiments/convert/research/probe.py`。依赖版本见[准备脚本](research/prepare.ps1)与[Rust 清单](research/engines.toml)。仅用固定样例测试允许原始 HTML 的配置。复测输出保存在 `.tmp/inline-lab/outputs.jsonl`。

性能复测在各版本的转换实验目录使用同一份 `examples/scopes.rs`，执行 `cargo run --release --locked --example scopes`，按计时文件中的进程顺序交替运行。
