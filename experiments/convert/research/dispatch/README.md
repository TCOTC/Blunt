# 首轮能否略过完整的块

以 `f8164ef81051206155d2661d4c9b4e919fdfcd15` 为共同对照。假设是保留 pulldown-cmark 的块和定义解析，只省去完整顶层块的行内冲突观察，就能改善含代码围栏的长文档。若逐字输出或首错改变，立即淘汰。若换位后整组结果翻向，或短前缀、立即回退等保护组持续退化，保留原入口。这批试验先于[样式修复](../../Styles.md)。补丁只供复核，正式库继续使用原调度。

## 分段条件

使用原有准备流程和已定位的重启点。以该点后的原文搜索 `<`、`~` 或 `]\[` 中的反斜线。只有落在第一个候选位置之前的完整顶层块才能直接交给 HTML 写出。顶层代码块自身覆盖候选位置时，从该块末尾继续找。遇到首个未能证明的块就把剩余事件和原坐标交还行内处理。仍由同一个 Parser 解析全文，保留后文定义和冲突重试。

- [roots](../results/roots/roots.patch) 用一个迭代器逐事件切换，写出端保持原样。
- [split](../results/split/split.patch) 让两段依次写入同一输出，共享本轮引用额度。切点要求顶层容器闭合且写出状态可以重置。表头、单元格、嵌套列表内部均不适用。若前段遇到 Destination，仍需排空以发现后续冲突。Expansion 立即停止。冲突重放从原检查点恢复整个受影响区域，不能只保留已写字节数。
- [replay](../results/replay/replay.patch) 在首轮完成后检查是否需要恢复，把后续尝试移出首轮泛型函数。检查仍涵盖遮罩、标签、重试、保护和旧定义修复，保留总轮数限制。须用新版本重新检查写出特化的代码体积与栈占用。

## 观测

对照[原事件记录](../InlineTrace.md)和[分流表](../results/roots/roots.tsv)。成功的 68 篇中，31 篇在入口外，6 篇完整略过行内观察，7 篇部分略过，24 篇立即交还。完整略过的是 015、022、035、057、060、061。022 的 Mermaid 围栏所在文档略过 805 个事件，061 从字节 2392 重启后略过 120 个。首轮共略过 2663 个事件，Text 与 Code 观察从 7497 次、235787 字节降至 6177 次、202852 字节。候选查找另覆盖 31767 字节。这些是逻辑区间，不能相减估计物理访存。

roots 和 split 的公共表摘要相同，split 另存[分段交接](../results/split/handoff.tsv)。050 单列，前段写出消费 75 个事件后报 Destination，再排空 237 个。该文未进入后段，前段报错且后段仍须处理的情形另用合成样例检验。历史[差分驱动](panel.rs)核对冻结原文、手写对照和成对转换。replay 复建共 4006 项，含 3127 项 HTML、856 项 Destination、15 项 Expansion、8 项 AmbiguousInline。两个库得出相同结果仍可能共享错误。

## 完整转换耗时

Windows x86-64、rustc 1.101.0、逻辑处理器 10。采用[配对方法](../../Paired.md)，正反调用顺序分别运行，每项每进程 16 对。下表为候选与同版对照的配对耗时比中位数，斜线两侧交换库的链接位置。小于 1 表示候选较快。各行来自不同运行窗口，不能相除推断两种候选的差异。

| 候选与原始结果 | real_forward | 022 | 061 |
| --- | --- | --- | --- |
| [roots](../results/roots/mirror.csv) | 0.97778 / 1.01664 | 0.79860 / 0.81771 | 0.87774 / 0.88300 |
| [split](../results/split/mirror.csv) | 0.95576 / 0.96141 | 0.69556 / 0.72292 | 0.81397 / 0.83872 |
| [replay](../results/replay/mirror.csv) | 0.92997 / 0.97887 | 0.69233 / 0.70445 | 0.81413 / 0.83665 |

real_forward 对成功文档整组计时。各行两种链接位置的 P10 至 P90 均跨 1。该组申请次数从 1061 降至 1026，累计申请从 4794898 降至 4789586 字节，堆峰值同为 216905 字节。单篇计时是子集，split 和 replay 比 roots 增测 035、069。roots 单独计时的立即回退样本中，11 篇在两侧都较慢，另 1 篇翻向。split 的立即回退样本中，5 篇两侧较慢，5 篇翻向，3 篇两侧较快。这是保留短前缀与立即回退保护组的依据。

对 split 固定两套二进制再做[分窗复核](../results/split/confirm/review.json)。每窗两种位置各跑正反顺序，每项每进程 24 对，奇数窗先跑换位版。启动前 CPU 上限 42%，过程均值上限 45%，最大值上限 55%。[调度记录](../results/split/schedules.txt)保留延期与被排除的尝试。六窗中整组有四窗两侧均较快，窗口中位数的中位数为 0.966965 和 0.984765。022、035、056、061 每窗两侧均较快。065 有一窗两侧均较慢。cross_inline_code 每窗都随位置翻向，两侧中位数为 0.94193、1.10346。没有样本达到至少五窗双侧退化且两侧中位数均高于 1.01 的复查条件。固定构建的不同窗口不能代表独立重编译。现有证据支持继续验证完整块分段，整体收益仍有不确定性。

## 离线核验

在仓库根目录用 PowerShell 7 和 Python 执行。归档保留原始尝试、排除记录、内存、输入与构建摘要。以下命令读取归档并重算分组、比率和分窗回执。

~~~powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$r = 'experiments/convert/research'
$a = "$r/results"
python -B "$r/dispatch/route.py" "$a/roots" --split "$a/split"
foreach ($v in 'roots','split') {
    $d = "$a/$v"
    python -B "$r/dispatch/paired_route.py" "$d/ab" "$d/ba" "$d/mirror.csv" "$a/roots" $d
}
python -B "$r/dispatch/confirm_windows.py" --archive "$a/split"
python -B "$r/mirror.py" "$a/replay/ab" "$a/replay/ba"
~~~

## 历史源码与差分

按[行内观察](../InlineTrace.md)先生成 `.tmp/inline-trace/cases`。按[配对说明](../../Paired.md)准备本机锁定依赖，使用全新输出目录。省略 `--cases` 只复原源码并校验摘要。以下构建不会启动计时。

~~~powershell
$v = 'replay'
$restored = ".tmp/rebuild-$v"
python -B "$r/dispatch/rebuild.py" $v $restored --cases .tmp/inline-trace/cases
~~~

[历史断言](historical.rs)包含当时的围栏与转义波浪线反例，只用于复现旧行为。当前正确性以[正式回归](../../tests/styles.rs)为准。[后文信息界限](../../../../docs/Lookahead.md)的标准语法样例单独保存在 [commonmark_evidence.rs](commonmark_evidence.rs)。

重建计数时，将上例的 `$v` 改为 `roots` 或 `split` 并先复原相应源码。探针依次应用公共和分段补丁。不同副本各用独立构建目录，防止同名库复用其他版本产物。冻结输入目录按[文档恢复](../../Documents.md)准备。

~~~powershell
$probe = ".tmp/probe-$v"
$out = ".tmp/count-$v"
New-Item -ItemType Directory -Path $probe -ErrorAction Stop
Copy-Item "$r/inline_trace.py","$r/inline_trace.rs" -Destination $probe
git -c core.autocrlf=false apply --ignore-space-change --directory=$probe "$a/roots/roots-trace.patch"
if ($v -eq 'split') {
    git -c core.autocrlf=false apply --ignore-space-change --directory=$probe "$a/split/split-trace.patch"
}
python -B "$probe/inline_trace.py" prepare $out --crate "$restored/candidate" --corpus .tmp/recovered-documents
cargo test --manifest-path "$out/Cargo.toml" --locked --offline --lib -j 1 --target-dir "$out/target" inline_trace::frozen -- --ignored --exact --test-threads=1
python -B "$probe/inline_trace.py" report $out --expect "$a/$v/summary.json"
~~~
