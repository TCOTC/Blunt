# 真实文档往返

这组试验检查 HTML 导入是否改变文字、格式边界、代码、链接目标或块结构，再检查重复转换是否稳定。[历史汇总](documents.csv)以 `6baac73` 为基础的旧工作树快照为对照，包含当时尚未提交的行内格式、引用和导入修正。合并行内配对、引用恢复、块处理和 IPv6 主机修正后，按冻结清单重放，所有成功文档的各轮字节摘要和预期拒绝均与旧快照一致。空白和地址候选的结果仅适用于各自的试验版本。

[行内观察与重放](research/InlineTrace.md)另按冻结原文核对主解析器入参、预处理、重放和反引号区间。

## 样本与判定

冻结 Blunt 文档、本地参考仓库说明和 Go 模块的 README，按原始 UTF-8 字节去重，排除空文件、链接文件和超出大小上限的文件。来源版本和实际输入的 SHA-256 分别记录，工作树内容可能与提交不同。[汇总](documents.csv)按文档计数，末列为成功样本首次导入的 Markdown 总字节数。各方案成功范围不同时，总字节数不能直接比较。

从原文生成 HTML，依次导入 Markdown 并重新渲染，随后重复导入和渲染。首轮按[片段树比较规则](examples/corpus.rs)核对元素、属性和文本，保留代码内空白，并按原始 HTML 字节复核空白变化的位置。

- `exact` 为首轮 HTML 逐字相同。`whitespace` 为仅折叠普通空白后片段树相同。`edge_space` 为额外忽略段落首尾或硬换行前的普通空白后相同。`other` 为仍需检查的差异。以上分类互斥。
- `stable_markdown` 比较首次和再次导入，`stable_html` 比较连续重新渲染的结果。稳定性无法单独证明首轮保真。
- 旧快照 `snapshot` 的成功样本只观察到普通空白变化。段落首尾差异常见于转义为文字的原始 HTML。[Pleasant 的接口说明](https://github.com/friendlymatthew/pleasant/blob/e07e66fe3913314fb97094d76ad7999d1161722d/docs/overview.md)使用 `Stream::map` 作为链接目标，正向转换按当时的地址规则返回 `Destination`。

## 软换行

[CommonMark 参考快照](https://github.com/commonmark/commonmark-spec/blob/9103e341a973013013bb1a80e13567007c5cef6f/spec.txt)允许把软换行渲染为换行或空格。[Lute 的中文说明](https://github.com/88250/lute/blob/v1.7.8/README.md)包含中文段内折行。Chrome 在中文语言环境、宽容器及 `white-space: normal` 下，旧快照成功样本首轮的 `innerText` 和 `Range.getClientRects()` 均相同。改用 `pre-wrap` 后，空白变化可见。试验页禁止加载外部图片，结果限于当时的样式和浏览器。

- `physical` 将内部换行直接写成 LF。链接文字和强调可能被判为含块内容，表格单元格也有同样限制。[markdown-it 的架构说明](https://github.com/markdown-it/markdown-it/blob/afc279eb12917c9dc336cd366ab369d4ee955913/docs/architecture.md)开头的元数据在该解析配置下形成多行 Setext 标题，改写成 ATX 标题后，续行变成独立段落。
- `entity` 将内部换行写成 `&#10;`，保留文字中的换行，但普通段落也会出现字符引用。`bounded` 在段落、引用和列表中写 LF，在标题、行内元素和表格中写字符引用，行内元素边缘沿用原有折叠规则。对两者都成功导入的文档，`entity` 与 `bounded` 的重渲染 HTML 彼此逐字相同。与首轮 HTML 的差异见[历史汇总](documents.csv)。
- `bounded` 另核对了行首缩进、列表标记、标题、引用定义、代码、硬换行和表格。导入时，普通 HTML 源码排版换行与 Markdown 软换行都可能表现为 LF。是否保留取决于导入语义，暂保留原有折叠规则。

## IPv6 主机

旧快照把独立样本 `https://[2001:db8::1]/` 的主机写成 `%5B2001:db8::1%5D`，本机 Node 的 `URL` 构造器无法解析。[HTML 导入](src/markdown.rs)和 [pulldown-cmark 的 HTML 写入](https://docs.rs/crate/pulldown-cmark/0.13.6/source/src/html.rs)都用 [escape_href](https://docs.rs/crate/pulldown-cmark-escape/0.11.0/source/src/lib.rs)，单改导入后，重新渲染仍会编码主机括号。

当前实现双向共用[主机识别规则](src/address.rs)。只检查 `http://`、`https://` 和 `//` 开头的地址，协议名忽略大小写。取 `//` 之后到首个 `/`、`?`、`#` 或地址末尾之间的部分，跳过最后一个 `@` 及其之前的用户信息。括号内须能解析为 `Ipv6Addr`，显式端口须为 `u16` 范围内的 ASCII 十进制数字。这段地址含反斜杠（包括用户信息内）或主机、端口不符合上述条件时，沿用原转义。路径、查询和片段中的方括号仍编码，已有的 `%5B`、`%5D` 保持原样。

- 导入时原样写出带括号的 IPv6 字面值，分别转义前后两段。导入仍拒绝地址中的 CR、LF，并去除两端 ASCII 空白。内部制表和反斜杠等字符经转义仍可能改变地址的解析结果。
- [渲染](src/lib.rs)在链接或图片起始事件处，按标签前缀和转义后的地址前缀长度定位主机，记录字节位置、宽度和解析值。请求下一事件时，先核对标签前缀、`%5B`、`%5D` 及其间的 IPv6 地址，再将两处编码原地还原为方括号。定位只累计转义长度，无需在堆上构造临时编码串。输出预算预先补回还原方括号节省的字节。图片说明中的嵌套地址仍受地址规则和引用预算约束，只对实际输出的 `href` 和 `src` 定位。
- 该方法依赖 pulldown-cmark 0.13.6 在请求下一事件前写完当前地址，包括读取图片说明之前写完 `src`。核对失败或渲染结束仍有待恢复的主机时返回 `Destination`。升级依赖时需复核标签前缀、转义格式和事件消费时序。主树[地址测试](tests/ipv6.rs)已通过，覆盖用户信息、端口、自动链接、嵌套图片、伪标签、引用标题、前缀复用与重试、地址拒绝及引用超限。

历史对照中，修改共用转义库仅保留 IPv6 主机括号的候选修正了地址样本，并保持旧版完整文档各轮输出和 CommonMark 分类。全面保留方括号会改变查询与路径。应用层重组标签会重复处理图片说明并提前分配临时字符串，逐次拦截 `write_str` 则依赖上游的分片方式。本机 `.tmp/inline-next/docs/ipv6offset/` 是按事件定位的早期候选，保留了当时的临时编码串，早于主树的端口范围与反斜杠检查。

## 重放冻结语料

在 Blunt 根目录用 PowerShell 7.2 或更高版本执行。先用锁定的依赖构建待核对的命令行程序，再运行[重放脚本](research/documents.ps1)。`-Corpus` 指向含 `inputs.tsv` 和 `inputs/<id>.md` 的本机冻结目录，复制语料时需保留清单与原文的原始字节。

已有[逐篇预期](research/documents.tsv)指定的 Git 对象和 Go 模块缓存时，可用[离线恢复脚本](../compare/recover.py)重建输入。脚本通过 Git 读取本仓库与参考仓库中的指定提交。浅克隆需要保留对应提交和文件对象。参考仓库默认位于 `.tmp/`，可用 `--references` 指定父目录。以下目录名对应冻结时的来源。

- `cmark`、`commonmark-spec`、`markdown-it` 分别对应 [cmark](https://github.com/commonmark/cmark)、[CommonMark 规范](https://github.com/commonmark/commonmark-spec)和 [markdown-it](https://github.com/markdown-it/markdown-it)。
- `lezer-markdown`、`markdown-cjk-friendly`、`pleasant` 分别对应 [Lezer Markdown](https://code.haverbeke.berlin/lezer/markdown)、[markdown-cjk-friendly](https://github.com/tats-u/markdown-cjk-friendly) 和 [Pleasant](https://github.com/friendlymatthew/pleasant)。
- `thetarnav-streaming-markdown`、`vercel-streamdown`、`wooorm-markdown-rs` 分别对应 [streaming-markdown](https://github.com/thetarnav/streaming-markdown)、[Streamdown](https://github.com/vercel/streamdown) 和 [markdown-rs](https://github.com/wooorm/markdown-rs)。
- Go 模块按清单中的模块名与版本查找源码或缓存 ZIP。默认使用参考仓库父目录下的 `inline-lab/gomod/`，可用 `--gomodcache` 指定包含 `github.com/` 或 `cache/download/` 的目录。

仓库内的 `documents.tsv` 按字段读取，可使用 LF 或 CRLF。恢复脚本按 CRLF 和末尾换行重建 `inputs.tsv`。原文逐篇按长度与摘要认定，部分文件含混合换行。Git 原始对象与工作树的换行可能不同，脚本只接受与摘要匹配的字节。复制冻结目录时要保留每个文件的原始字节。

下面使用新目录。已有冻结原文时，可直接构建并运行重放脚本。需要核对直接导入时，先用 `--renderer` 生成并验证 `current/*.h1`。

```powershell
cargo build --locked --release --jobs 1 --manifest-path ./experiments/convert/Cargo.toml --target-dir ./experiments/convert/target --bin blunt-convert
if ($LASTEXITCODE -ne 0) { throw '命令行程序构建失败' }
$corpus = '.tmp/recovered-documents'
$cli = './experiments/convert/target/release/blunt-convert'
if ($IsWindows) { $cli += '.exe' }
python -B experiments/compare/recover.py $corpus --renderer $cli
if ($LASTEXITCODE -ne 0) { throw '恢复失败' }
& ./experiments/convert/research/documents.ps1 -Corpus $corpus -Coverage Report
```

- 脚本按 SHA-256 核对冻结清单，再与[逐篇预期](research/documents.tsv)核对来源、版本、字节数和原文摘要。冻结清单的 SHA-256 为 `8C4101CF623ACFB7EB6556CE79006FFC61CA0370F8A63DCC6AA28468BFC9A68E`。
- 脚本通过标准输入输出串行传递原始字节。首次渲染、首次导入和重新渲染分别核对 `h1`、`m1`、`h2` 的 SHA-256。旧快照的成功样本往返稳定，后续 `m2`、`h3`、`m3` 依次复用 `m1`、`h2`、`m1` 的摘要。预期拒绝的样本核对失败阶段、退出码、空标准输出和错误类型。
- 重放按字节判定，首次不符即停止。完成时打印总篇数、成功篇数、预期拒绝篇数和程序摘要。记录结果时应同时保留待测源码版本及工作树状态。程序摘要用于标识本次运行的二进制文件。

## 直接导入的覆盖范围

本轮本机的命令行重放记录为 68 篇完成、1 篇预期拒绝。独立的覆盖测试记录 68 篇首轮 HTML 全部直接导入，共 527,934 字节，与强制建树结果相同。前者核对多轮输出，后者核对识别路径。原始记录分别在 `.tmp/round-next/root/replay-final.log` 和 `.tmp/round-next/root/coverage-final.log`。

省略 `-Coverage` 时仅核对命令行程序的多轮输出。`-Coverage Report` 另行核对首轮 HTML 文件摘要，并运行当前源码的[直接导入覆盖测试](src/markdown/simple/coverage.rs)。逐篇比较自动导入与强制建树的 Markdown，试写完整篇且结果相同记为 `direct`，放弃试写记为 `fallback`。`-Coverage Direct` 还要求所有可导入样本均直接写出。两种模式都按清单核对报告篇数。

按篇数或 HTML 字节统计覆盖率时，分母只包含 `direct` 和 `fallback`。`forward-rejected` 表示正向拒绝，由命令行重放核对。`history` 取自旧快照分类，`features` 取自当前片段树，特征可重叠。首轮 HTML 来自同一渲染器。外部输入的早晚回退另见[配对试验](Paired.md)，两条路径共用写出器的保真检查见[块与容器](Blocks.md)。

## 正向回退

在仓库根目录将 `$corpus` 指向已核对的冻结语料。运行[正向覆盖检查](src/simple/tests.rs)时，直接写出、自动选择与强制通用解析均须保持输出和错误一致。接受直接写出的样本还核对剩余额度。

```powershell
$env:BLUNT_CORPUS = (Resolve-Path -LiteralPath $corpus).Path
cargo test --manifest-path experiments/convert/Cargo.toml --locked --release --jobs 1 --lib simple::tests::forward_coverage -- --ignored --exact --nocapture
```

`direct` 表示完整命中。`guard` 表示首个 `<` 预检即退出，绕过预检后仍未能完整写出。`guard-only` 表示仅预检阻塞，须另查是否可以放宽。`body` 表示进入正文扫描后回退。`discarded_html_bytes` 计外层恢复检查点时丢弃的 HTML，列表内部撤销量另计。`unguarded_html_bytes` 仅用于观察取消预检的代价。两者都无法衡量通用解析所需的工作量。

`retained_source_bytes` 和 `retained_html_bytes` 只计回退时实际保留的原文范围与 HTML。首轮完整命中 7 篇共 10075 字节，正文回退丢弃 6049 字节 HTML。加入[容器处理与前缀复用](Paragraphs.md)后，`006`、`025`、`026` 和 `033` 也能直接写出，完整命中 11 篇共 14506 字节。

加入容器处理和前缀复用后，正文回退 20 篇，其中 11 篇可保留前缀，合计保留 5609 字节原文对应的 6052 字节 HTML，丢弃 438 字节 HTML。`007` 和 `010` 分别保留 1633 与 215 字节原文，`062` 保留 695 字节，后缀的引用定义仍交给通用解析。预检阻塞的 38 篇共 382420 字节，旁路后仍全部回退。以完整命中和实际切点扣除后，首次交给通用路径的原文共 430231 字节，这个值不包括内部重试或重复扫描。实际耗时见[配对试验](Paired.md)。

对齐 `a4af507` 的 `real_forward` 计时要排除 `050`。这篇有 3156 字节，在预检退出，通用路径按地址规则拒绝。其余 447190 字节中，379264 字节仍在预检退出。首次送通用路径的原文从 437115 降到 427075，减少约 2.30%。丢弃的试写 HTML 从 6049 降到 438，减少约 92.76%。两个指标的分母不同，均不能换算为耗时降幅。

加入同列平铺列表后，完整命中仍为 11 篇。逐篇只有 `062` 改变，保留原文从 695 增至 4799 字节，对应 HTML 从 712 增至 5008 字节，外层丢弃从 3 增至 44 字节。正文回退共保留 9713 字节原文和 10348 字节 HTML，外层丢弃 479 字节。首次交给通用解析的原文共 426127 字节，排除 `050` 的 `real_forward` 为 422971 字节。

加入[文末定义补写](Paragraphs.md)后，`062` 是本组唯一实际恢复到检查点并补写的文档。首轮保留 5008 字节 HTML，撤回 44 字节，补写 634 字节，最终长 5642 字节。`trial_written_bytes` 实测 5686 字节。因补写成功，`discarded_html_bytes` 为零。`013` 的末行看似定义，向前一行遇到带空格的键，分隔条件失败。`retry=none` 也可能已经探测文末并分配查找表。

本轮完整命中 12 篇共 19949 字节。正文回退 19 篇，共保留 4914 字节原文和 5340 字节 HTML。首次交给通用解析的原文为 425483 字节，排除 `050` 后为 422327 字节。预检即退出的 38 篇仍占主要部分。

[写入计数](../../docs/ReferenceWrites.md)只在测试构建中启用。`buffered_html_bytes` 是转入通用解析前或直写完成时的有效长度。`list_rewinds` 与 `list_undo_bytes` 记录列表撤回次数和字节。`retry` 区分未开始补写、命中与失败。`retry_undo_bytes` 和 `retry_written_bytes` 分别计恢复时丢弃的字节和恢复后实际追加的字节。`final_html_bytes` 只记录成功时的交付长度。

## 证据范围

仓库保留历史汇总、逐篇来源和预期摘要。原文、历史分类器、候选源码与原始输出保存在本机。`snapshot` 的摘要取自 `.tmp/inline-next/docs/bulk_verify/current/`，其中 `current` 仅指试验开始时的版本。其余空白候选对应同级同名目录。

逐篇预期中的 `group` 是旧快照首轮 HTML 的历史分类。重放只比较待测程序与旧快照各阶段的输出和错误。即使差异只涉及普通空白，摘要也会变化。重新判断差异性质需检查变化阶段的原文与输出，必要时复用历史分类器或另做浏览器对照。[规范样例与导入对照](README.md)各自使用独立样本。
