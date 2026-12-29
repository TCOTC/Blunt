# 引擎与比较范围

## 完整转换

[进程适配器](adapter.py)让各引擎读取同一份 UTF-8 原文，保留原始换行。进程启动、读文件、输入校验、初始配置、首次转换和进程间通信在计时区间外。每次计时调用都重新解析并生成 UTF-8 HTML，累计输出字节数，计入同步释放。Go 和 Node 的垃圾回收可能跨批次，Node 的即时编译也可能延续到测量阶段。

- [Rust 入口](src/main.rs)使用本机 rustc 1.101.0，依赖见 [Cargo.lock](Cargo.lock)。Blunt 当前调用本仓库的 [blunt-convert](../convert/src/lib.rs)，底层使用 [pulldown-cmark 0.13.6](https://github.com/raphlinus/pulldown-cmark/tree/014b61d38d235f382935bb676bab872b7680afa2)。两条路径都启用表格和删除线，按输入字节数预留输出空间。pulldown 对照直接把事件交给 `html::push_html`。Blunt 另检查输出预算和链接目标，遇到左尖括号时还会检查行内标签及配对冲突，必要时重试。两者的差异反映这些处理及写出路径的综合成本。
- [comrak 1.5.0](https://github.com/kivikakk/comrak/tree/7ca2e7fd98b5055c6a06314de9ff7e880d35d963) 启用表格、删除线及原始 HTML 输出。`markdown_to_html` 每次新建 Arena 和完整语法树，从空字符串开始写出。
- [C 入口](native/native.c)使用本机 GCC 16.2.0，按[固定提交](build.ps1)分别静态链接。[cmark 0.31.2](https://github.com/commonmark/cmark/tree/67e04302ad37a169f76fc2460ad54ccf6577f85f) 调用 `cmark_markdown_to_html`。[cmark-gfm 0.29.0.gfm.14](https://github.com/github/cmark-gfm/tree/7fe8904ee31fa24b772ae565c4908b1394850de6) 在进程内注册扩展，每次创建解析器并挂载表格和删除线。两者均使用 `CMARK_OPT_UNSAFE`，计入 `strlen` 扫描结果的成本。
- [MD4C 0.6.0](https://github.com/mity/md4c/tree/f9e5eb232b95b737373ae706648cb75bd259ed1a) 调用 `md_html`，启用表格、删除线和 XHTML 输出。适配器按输入长度预分配缓冲区，通过回调复制输出并按需扩容。
- [Lute v1.7.8](lute/go.mod) 使用本机 Go 1.27.5，模块校验值见 [go.sum](lute/go.sum)。[Go 入口](lute/engine.go)与 C 一样使用 Windows 性能计数器（QPC）。启用表格、删除线及引用式链接，关闭软换行转硬换行、代码高亮、自动空格、术语修正、表情和自动链接等处理。每次调用 `Markdown` 重建树与渲染器。词法分析可能原地处理 CRLF、CR 和空字符，首轮检测到改写时，每次计时调用前在循环内恢复原文。
- [Node 入口](engine.mjs)使用本机 Node 26.15.1，版本与包摘要见 [pnpm-lock.yaml](pnpm-lock.yaml)。markdown-it 15.2.2 开启原始 HTML 与 XHTML 输出，关闭自动链接、排版替换和高亮。marked 18.4.4 使用同步 GFM 模式。两者均保留软换行，复用已解码的 JS 字符串，计入 `Buffer.from` 生成 UTF-8 字节的成本。

## 解析诊断

[Rust](src/parse.rs) 和 [C](native/parse.h) 的 `-parse` 模式沿用各自的语法选项。pulldown 完整消费事件流，在每个事件处使用优化屏障，确保触发行内解析。MD4C 调用 `md_parse`，计入空回调的分发成本。comrak、cmark 和 cmark-gfm 构建并释放完整语法树。结构遍历计数只用于首包核验，计时批次返回成功次数。事件交付、回调分发与树的生命周期不同，完整转换与解析耗时之差也受分配和缓存影响。Blunt 仅参与完整转换。

## 核验与边界

[受控语料](corpus.py)直接给出预期 HTML。[真实文档](real.py)按[冻结清单](../convert/research/documents.tsv)核对输入和历史首次渲染摘要，反映既有行为。[输出核验](check.py)区分字节一致、[受限片段比较](semantics.py)等价、差异和无法分类。完整转换计时要求每个入选引擎的首次输出与预期逐字节一致。批次总长度检查无法识别等长内容变化。标签、转义和地址策略的差异另行记录，单个样本一致只能说明该输入在当前配置下产生相同输出。

[结构签名](structures.py)统计选定的块和行内节点。紧列表的段落事件与文本分片因接口而异，签名跳过这些项目。纯正文只核对文档根。计数相同也可能存在嵌套顺序、文本或链接目标差异，需结合相同输入的完整输出核验。

[浏览器试验](browser/study.mjs)单独比较 JS 字符串输入到独立字节数组的路径。Blunt 通过 [Wasm 接口](browser/src/lib.rs)接收字符串并返回 HTML 字节，包含跨边界传输。markdown-it 和 marked 用 `TextEncoder` 编码结果。额外的字节输入接口用于核验。浏览器使用 `performance.now()`，结果与 Node 分开解读，页面排版、绘制与编辑器接入另测。

## 受控样例中的输出差异

以下结果来自本轮早期对[受控语料](corpus.py)和[地址策略样例](check.py)的实测，仅适用于上述命令行引擎的 HTML 输出配置。可按样例名和引擎名在 `results/html/checks.csv` 中复核分类。

- `separate_keys` 中，Blunt 保留 `<kbd>*</kbd> 与 <kbd>*</kbd>`，其余引擎输出 `<kbd><em></kbd> 与 <kbd></em></kbd>`，标签交叉。`literal_code` 中，Blunt 保留 `<code>*x*</code>`，其余引擎输出 `<code><em>x</em></code>`，嵌套完整但超出[比较器](semantics.py)允许的代码内容范围。比较器将这两类差异都标为 `unclassified`。
- `crlf` 输入 `A\r\nB  \r\nC\r\n`。各引擎都将软换行写成 LF。硬换行处 marked 输出 `B<br>C`，其余引擎输出 `B<br />\nC`。比较器忽略空元素写法的差异，保留 `br` 后的 LF。
- `ipv6` 中，Blunt、comrak 和 markdown-it 保留 `https://[::1]:8443/doc`，其余引擎将 `href` 中的主机写成 `%5B::1%5D`。
- `scheme` 输入 `[title](z:z)`。Blunt 按[地址规则](../convert/src/lib.rs)返回 `Destination`，HTML 为空。其余引擎生成 `href="z:z"`。
