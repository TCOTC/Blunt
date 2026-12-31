# 双向转换的配对试验

在一台 Windows 主机上把两个 Rust 库链接到同一个驱动中，检验字节等价的改动。默认控制组复制候选快照，关闭 [Markdown 直接写出](Paragraphs.md)与 [HTML 直接导入](Blocks.md)的试写入口。通用解析器、输出预算和依赖保持相同。比较不同版本时，可在 `prepare` 指定 `--before` 和 `--source`，参数都指向含 `lib.rs` 的源码目录。固定使用当前项目锁定的依赖，只适用于兼容这些依赖与转换接口的快照。

[行内预筛消融](research/InlineWork.md)对照观察区间、分配与交换链接位置后的实测耗时。[完整块分段](research/dispatch/README.md)核对首轮观察、写出交接与独立重放，并用固定构建复查不同时间窗口。

## 复现

在仓库根目录用 PowerShell、Python 和 Rust 操作。`--corpus` 指向[离线恢复](Documents.md)并生成首轮 HTML 的目录，省略时仅生成合成样本。`prepare` 使用新目录，`run` 从该目录续测。采样前运行[输入与汇总测试](research/test_pairs.py)。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$core = [Environment]::ProcessorCount - 1
$lab = 'experiments/convert/research'
$run = '.tmp/paired/general'
python -B -m unittest discover -s $lab
python -B "$lab/pairs.py" prepare $run --core $core --corpus .tmp/recovered-documents --wait 180
python -B "$lab/pairs.py" run $run --core $core --wait 90
```

[驱动](research/pairs.py)用 Cargo 构建锁定依赖，再用相同 Rust 编译器与发布优化参数编译两份源码。保留输入、源码、驱动、工具版本和程序摘要。未指定 `--before` 时，在公开入口越过整个块试写及其内部重试，按相同的输出余额、首个尖括号和完整原文调用通用渲染。`run --memory-only` 可先核对输出与分配。用 `--cases` 选择指定文件的主名，续测沿用第一次选定的集合和配对次数。变更选择时另建目录。

在 `prepare` 指定 `--corpus` 后，`run` 加 `--cases 006 033 062 real_forward` 可单独计量对应编号的 Markdown 文档和按文件名排序的整个集合。单篇和整组共用冻结文件。省略 `--cases` 时只运行顶层样本。续测显式传回相同的 `--core`、`--pairs` 和样本选择。更换计划时从新目录重新准备。

## 核对源码

[来源核对](research/source_identity.py)先重算采样记录，再核对两份源码、配对驱动、测量程序源码、主机计数模块和锁文件。`--source` 与 `--before` 可传本地提交哈希或 `src` 路径，`--driver` 可传提交哈希或仓库根目录，检查 `pairs.py`、`paired.rs`、`machine.py` 和 `Cargo.lock`。关闭直接写出的对照由候选派生，省略 `--before`。新构建尚未采样时可显式使用 `--build-only`。语料生成器可独立变化，另传 `--inputs` 指向准备后的 `inputs` 目录核对完整语料树。工具链与生成程序的身份另见 `build.json`。

```powershell
$lab = 'experiments/convert/research'
python -B "$lab/source_identity.py" "$lab/results/blocks" --before 1f04f20 --source a4af507 --driver 66a9c00 --replay-eol
python -B "$lab/source_identity.py" "$lab/results/breaks" --before e1d91de --source 4cac2cc --driver 4cac2cc --replay-eol
python -B "$lab/source_identity.py" "$lab/results/lists" --before 4cac2cc --source 5266c27 --driver e47fb67 --replay-eol
python -B "$lab/source_identity.py" "$lab/results/references" --before 5266c27 --source f255454 --driver 320e22e --replay-eol
```

默认逐文件按原字节核对，Git 对象与 Windows 工作区可能换行不同。`--replay-eol` 在内存中对源码与驱动分别尝试 LF、CRLF 和仅末行 CRLF，列出命中形式，仅接受完整摘要相同的重建结果。上述两组按此方法复核通过。用 `--before a4af507 --source e1d91de --driver e1d91de --replay-eol` 核对 `guard` 仍会报告独立测试文件差异并返回失败，下文列明原因。另以准备时保留的 `inputs` 目录复核 `blocks`、`guard` 与 `breaks`，分别有 223、232 和 248 个输入文件与记录逐字节一致。`lists` 的两种构建顺序均核对了两份源码、驱动和 248 个输入文件。交换构建位置的结果另用 `mirror.py` 复核。

## 比较方法

[配对程序](research/paired.rs)在计时外先比对每篇完整输出。分配阶段还把候选 HTML 导入与强制建树的结果比对。拒绝行为由[真实文档](Documents.md)、[单元测试](tests)和规范样例独立核验。调用前准备原文，计入转换、写出和释放结果的成本。一组真实文档的单次调用按文件名排序处理整个集合，独立转换各篇。

- `memory.csv` 使用独立分配计数程序，记录分配次数、累计字节与同时持有的峰值。输入集合与基准准备阶段的内存另计。
- 各方向在独立进程内预热并按较慢一方校准重复次数，轮流先跑基线和候选。第二次反转顶层样本顺序与首个执行方，集合内各篇仍按文件名排序。采样前和运行中核对系统负载，超限会隔离整份记录。`summary.csv` 把候选用时除以基线用时，分别列出实际执行顺序、顶层样本顺序、总体中位数及分位点。单轮差异、顺序反转和分位区间跨过一都应保留。
- [样本](research/inputs.py)有普通段落、标题中断、样式冲突、紧列表、引用式链接与 HTML 导入。`import_late_span` 和 `import_late_unknown` 的内部 CRLF 会在预检触发回退。对照真正的末尾回退时使用 `_lf` 结尾的样本，同时比较前置失败与可完整直接识别的版本。合成样本放大特定分支，真实文档的收益需另看。
- [跨解析器对照](../compare/README.md)使用独立引擎进程、运行时配置和计时口径。配对耗时比只能比较指定的 Rust 实现，不能折算成跨引擎排名。

## 边界样本

- `simple_early_*` 和 `simple_late_*` 中单独移动标题或紧列表可以完整命中。含 `_loose_` 的版本移动松列表，空行后的同类列表项使试写放弃。两端分别用[直接写出测试](src/simple/tests.rs)核对识别与等价。
- `import_code_list` 在有序列表内混合代码、显式段落和子列表。`_early` 与 `_late` 分别将首组或末组的代码闭标签写成大写，输入长度与期望输出相同。由[导入测试](src/markdown/simple.rs)独立核对两端回退及输出。
- 分配计数表示单线程请求，峰值为同时持有的字节数。批次耗时的分位点反映重复调用的平均值分布。配对程序监测整机忙碌率，单核抢占和频率变化仍会影响结果。

## 直接路径与通用路径

以 `482608a` 的源码和驱动为准。Windows 11，Ryzen 7 7840H，逻辑处理器 `10`。[构建记录](research/results/general/build.json)保存工具链、输入和两个源码快照的摘要。[计划](research/results/general/plan.json)固定顺序与重复次数。[首轮](research/results/general/ab0.json)整机平均负载 52.60%，排除后重测。[正序](research/results/general/ab1.json)与[反序](research/results/general/ba0.json)的平均负载分别为 39.17% 和 41.67%。在仓库根目录运行 `python -B experiments/convert/research/pairs.py review experiments/convert/research/results/general` 可从原始记录复核指纹关联、采样筛选、分配表与[耗时汇总](research/results/general/summary.csv)。复核只检查归档内的一致性，重建程序与重放输入另按上文操作。

- 真实样本仅纳入[冻结语料](Documents.md)中完成转换的文档。Markdown 转 HTML 的耗时比中位数为 0.983，正序、反序分别为 0.992 和 0.982，P10 至 P90 为 0.857 至 1.356。整组优势尚不明确。[分配表](research/results/general/memory.csv)中分配次数从 1138 降到 1105，峰值同为 216905 字节。
- 将同一批 HTML 导入 Markdown 的耗时比中位数为 0.151，P10 至 P90 为 0.129 至 0.194。分配次数从 53908 降到 1925，同时持有的峰值从 353808 降到 68296 字节。这里的 HTML 由 Blunt 写出，外部富文本的标签布局可能触发不同路径。
- 与[同机对照](../compare/Results.md)共享输入的 `cross_inline_tags` 比值为 0.048。`cross_lists_quotes`、`cross_references` 和 `cross_mixed` 都接近一。松列表置于末尾的 `simple_late_loose_512` 为 1.074，两个执行顺序的中位数均高于一，分位区间跨过一。优先验证已完成块的复用，并保留引用定义、容器归属与错误先后的反例。

## 容器与前缀复用

在同一主机与逻辑核比较 `1f04f20` 和 `a4af507` 的 `experiments/convert/src`。使用本节配套驱动，将两个目录分别传给 `--before` 和 `--source`，再另建目录交换参数。两次 `prepare` 均指定 `--corpus`，运行时用 `--cases $cases` 和 `--pairs 16` 传入[计划](research/results/blocks/plan.json)中的样本和配对次数。原记录使用逻辑核 10，复测时按本机选择可用的同一逻辑核。旧版与新版的区别包括行分类、容器支持和前缀复用，配对只估计这些改动的合计影响。

```powershell
$lab = 'experiments/convert/research'
$cases = (Get-Content "$lab/results/blocks/plan.json" -Raw | ConvertFrom-Json).cases
python -B "$lab/mirror.py" "$lab/results/blocks" "$lab/results/blocks-swapped"
```

[复核程序](research/mirror.py)先分别重算[原位](research/results/blocks/summary.csv)和[换位](research/results/blocks-swapped/summary.csv)的汇总，再检查源码互换、输入、工具链、计划、按版本对齐的分配记录。两次均逐对计算新版用时除以旧版用时，再各自取分位数。先汇总再取倒数可能改变偶数个样本的中位数。原位正反序平均 CPU 负载为 35.23% 和 29.57%，换位为 26.33% 和 25.02%。换位可以暴露部分代码布局和顺序偏差，两次仍来自同一台机器。

- 冻结样本 `006` 的两次中位数为 0.336 和 0.349，`033` 为 0.187 和 0.193。两者分别用到多段引用加围栏、列表正文续行。`025` 和 `026` 的独立围栏也获益。`007` 和 `062` 仍走通用解析，部分前缀可复用，`062` 两轮的 P90 均略高于一。
- `cross_lists_quotes` 为 0.082 和 0.095，`cross_mixed` 为 0.156 和 0.150。将松列表放在文末的 `simple_late_loose_512` 为 0.065 和 0.067，[分配峰值](research/results/blocks/memory.csv)从 1313872 降到 102984 字节。将同一列表移到开头则为 1.064 和 1.070，峰值相同。`cross_headings` 为 1.082 和 1.102。后两项的 P10 至 P90 跨一，需要保留作回退监测。
- 整组 `real_forward` 的中位数为 1.019 和 1.023，P10 至 P90 分别为 0.747 至 1.318、0.809 至 1.129。分配次数从 1105 降到 1083，累计字节从 5052942 降到 4964986，峰值保持 216905。单独采样的文档只占该组输入字节的 5.52%，按回退位置挑选。局部收益明确，整组提速仍缺乏证据。

### 逐篇定位

复用上述两份程序和冻结输入，各自另用空目录记录逐篇结果。`--cases` 传入成功文档的编号与 `real_forward`，并设 `--pairs 8`。在仓库根目录运行 `python -B experiments/convert/research/mirror.py experiments/convert/research/results/documents experiments/convert/research/results/documents-swapped`，复核[原位](research/results/documents/summary.csv)和[换位](research/results/documents-swapped/summary.csv)。`before_ns`、`after_ns` 为每批耗时除以重复次数后各自取的中位数。比值仍先逐对计算再取分位数。

两轮新版的逐篇中位耗时总和为 3.318 与 3.194 毫秒，前五篇均为 `031`、`065`、`068`、`030`、`020`，名次有变化。合计占原文字节 27.81%，占上述逐篇估计总和 35.65% 与 36.28%。三篇来自同一个 CJK 项目。五篇都在首个尖括号预检退出，两版逐篇分配记录相同。`031` 的峰值为 216905 字节，已达到整组峰值。`065` 的累计申请为 356952 字节，须区分行尾换行标签引发的预解析与实际冲突后的重试。

单独反复处理一篇与顺序处理整个集合的缓存状态不同。整组实测中位时间为 4.094 与 3.749 毫秒，配对中位比为 0.980 与 0.999，分位范围均跨一。单篇之和用于定位，整组时间仍以集合调用为准。

### 未采纳的试验

在同一冻结集合上还试验了按名称预筛显式元素、按叶块分派、先写通用事件再在冲突时重建解析器。名称预筛依赖完整识别所有有效拼写，只有一个方向通过负载检查。叶块分派仍需处理紧列表的隐式段落，额外状态横跨折叠与配对，缺少合格的耗时记录。直接试写事件的正反序耗时比中位数约为 0.85 与 0.92，P90 均高于一。相对旧版少分配 88 次，累计多申请 123416 字节，晚到冲突可能再解析整篇。暂不引入另一套语义判断。以上为本机探索记录，未纳入正式配对归档。

只扩大容器识别会使部分文档推迟到更晚才回退，`007` 和 `010` 的失败位置后移就增加了无效写出。当前组合保留可证实的边界，参见[冻结文档覆盖](Documents.md)。强制后缀重启全部行内处理还需要证明全局开关与重放语义，见[复用条件](../../docs/Reuse.md)。

## 排除孤立的定义标记

以 `a4af507` 为基线，保持列表及其他语法不变，候选只将后缀中的 `]:` 检查改为从首个 `[` 之后开始搜索。依次以 `guard` 和 `guard-swapped` 为目录名，按上文交换两份源码，沿用[采样计划](research/results/guard/plan.json)。本轮目录内包含新增的[压力样本](research/inputs.py)。在仓库根目录运行 `python -B experiments/convert/research/mirror.py experiments/convert/research/results/guard experiments/convert/research/results/guard-swapped`。换位时的[首轮记录](research/results/guard-swapped/ab0.json)因负载排除。

- `guard_stray` 是[达到试写上界的引文](../../docs/Reuse.md)反复出现后接孤立的 `]:`。新旧耗时比中位数为 0.113 和 0.109，P90 分别为 0.142 和 0.139。两版都生成 757168 字节，旧版需从头重写，新版保留 757158 字节。[分配次数](research/results/guard/memory.csv)从 14311 降到 7，峰值从 8010368 降到 1200144 字节。
- `guard_incomplete` 末尾换成缺少目标的 `[x]:`，`guard_definition` 换成 `[x]: /a`。两种输入都保留原来的整篇回退，分配相同，耗时比分位区间跨一。按字节顺序排除不可能的定义仍不能排除所有无效定义。
- 冻结文档中，进入正文试写后回退的文档均处于等引用额度且无尖括号的分支。改动前后逐篇保留与丢弃字节不变。`real_forward` 的配对中位数分别为 0.923 和 1.031，不能把差异归于新条件命中。

核对[构建清单](research/results/guard/build.json)时，`e1d91de` 的发布源码与候选一致，独立测试模块 `simple/tests.rs` 在计时后调整了断言和排版。该模块仅在 `cfg(test)` 下编译，整个目录的摘要因此有差异。重建历史输入树须使用对应时期的生成器，`--cases` 只选择参与测量的样本。`blocks` 对应用于该次记录的 `66a9c00`，`guard` 使用 `e1d91de`。

## 独行换行的预解析

用 `e1d91de` 和本节[候选源码](src/inline/breaks.rs)比较 Markdown 到 HTML 的完整路径。按[计划](research/results/breaks/plan.json)选择样本、互换源码重跑，使用本节新增的[生成器](research/inputs.py)。复核命令如下。

```powershell
$lab = 'experiments/convert/research'
python -B "$lab/mirror.py" "$lab/results/breaks" "$lab/results/breaks-swapped"
```

[原位](research/results/breaks/summary.csv)和[换位](research/results/breaks-swapped/summary.csv)均比对完整输出。[换位首轮](research/results/breaks-swapped/ab0.json)因 CPU 负载排除。以下耗时比均按候选除以旧版对齐。

- `065` 在开头的 HTML 块中包含多行 `<br>`，探测至第 111 字节即可确认覆盖。中位数 0.661、0.694，P90 为 0.794、0.899。[分配次数](research/results/breaks/memory.csv)从 48 降至 32，累计字节从 356952 降至 219356，峰值从 141836 降至 129882。`real_forward` 的分配次数与累计字节降幅恰与该篇相同，峰值仍为 216905。整组中位数 0.993、0.985，两组 P10 至 P90 均跨一。
- 相同链接正文前加独行标签、HTML 块或围栏，`break_early`、`inside_early`、`literal_early` 的中位数分别为 0.723 与 0.705、0.700 与 0.702、0.700 与 0.737。移至文末或反复穿插时分位区间跨一。额外探测不一定命中，`outside_early` 中注释已闭合，后面的标签须回到完整判定。扫描尖括号与制作等长副本的工作仍随全文增长。

### 反例与消融

以下两版仅作本机探索，归档保留最终有界版本与原实现的配对。

- 仅在末候选所属的顶层块结束后停止消费事件，`065` 用时比为 0.854、0.816，分位区间跨一。仍构造完整块树，累计申请 351384 字节。任意子块的结束位置不能替代顶层条件。用 514 个竖线作表头，分隔线为 `-|` 重复 512 次再接 `-`，再放 512 行 `||`，末行放 `<br>`。[表格补空](https://github.com/pulldown-cmark/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/firstpass.rs#L448-L556)达到上限时，屏蔽后的末行会先作为单元格出现，再作为段落出现。按首个覆盖它的单元格结束位置截断会漏改。`break_table` 只用较少的行测重复分配。
- 由全文一半限制前缀时，`065` 的中位数为 0.721、0.696。`break_title` 在跨行引用标题中放入连续星号，截断后标题失效，新增节点使峰值从 174307 增至 2435234 字节。`break_table` 的累计申请从 12753416 增至 19051136。最终版将额外探测同时限定在前 256 字节与全文一半内，候选所在行须含完整 LF，前缀含 `[` 或 `|` 时直接用完整判定。这两例以及 `outside_middle` 的分配均回到旧版水平。固定上限约束额外解析的输入字节，未限制最终解析或整个进程的峰值。

## 平铺列表的列宽与松紧

[原位](research/results/lists/summary.csv)与[换位](research/results/lists-swapped/summary.csv)以 `4cac2cc` 为旧版。对齐后均按[同列列表](Paragraphs.md)除以旧版。换位时排除 [AB 首次](research/results/lists-swapped/ab0.json)和[再次](research/results/lists-swapped/ab1.json)采样，均超出主机负载限额。分配来自[同输入独立运行](research/results/lists/memory.csv)。

- `062` 保留原文从 695 增至 4799 字节，仅余 644 字节交给通用解析。配对中位数为 0.396 和 0.399，P90 为 0.574 和 0.441。峰值从 41913 降至 33721 字节。`real_forward` 中位数为 0.999 和 1.015，分位区间均跨一，峰值仍为 216905 字节。
- `list_dash_loose`、`list_star_loose`、`list_plus_loose` 在末项前插入空行，需把旧行从紧项重写为松项。两次中位数均在 0.146 至 0.232 之间。原本可直接写出的 `list_dash` 为 1.066 和 1.008，交替容器 `cross_lists_quotes` 为 1.142 和 1.075，分位区间均跨一。
- `list_star_miss` 仅在松列表末尾再放一行缩进的 `_`，旧行按紧项与松项各写一次后仍须交回通用解析。中位数 1.275 和 1.163，P10 分别为 1.020 和 0.998。累计申请同为 493556 字节，扩容发生得更早，峰值从 370236 升至 389208 字节。即使保留更早的块，也不能消除列表内部的无效工作。

局部消融用同一批列表另试过全列表先找空行、复制旧正文并插入松项外壳，以及让分行器逐行预判空行。完整预读增加短列表的额外检查，复制使属性转义样本同时持有大段旧输出。逐行预判与当前实现覆盖和分配相同，各自对旧版的计时无法辨明差异。采用首行后只查紧邻空行、其余沿用已有分行器的方案。见[写出界及反例](../../docs/ListOutput.md)。

## 集中定义的段落补写

[原位](research/results/references/summary.csv)与[换位](research/results/references-swapped/summary.csv)对照 `5266c27` 与 `f255454`，耗时比均按后者除以前者。使用[同一配对计划](research/results/references/plan.json)的样本顺序与重复次数。四次采样均满足既定限额，主机平均负载为 33.30% 至 44.79%。[分配记录](research/results/references/memory.csv)另测。两种构建顺序均核对了两份源码、驱动和 269 个输入文件。

- `062` 从保留前缀转为完整命中。中位比为 0.650 和 0.699，P90 为 0.753 和 0.738，峰值从 33721 降至 16633 字节。`real_forward` 为 0.989 和 0.952，两次 P10 至 P90 均跨一，峰值仍为 216905 字节。`013` 未能取到完整定义区，额外分配一次 148 字节。
- `cross_references` 为 0.167 和 0.158，峰值从 598732 降至 47896 字节。`ref_duplicate_first` 与 `ref_duplicate_last` 把被查询的定义分别置于一串重复键之前、之后，定义与空行恰好填满探测窗口。两例中位比均在 0.169 至 0.194 之间，峰值从 683048 降至 27820 字节。
- 线性查表原型按正文顺序找第一个命中。把 `[k]: /` 放在 584 条同名无关键之后时，1024 次使用需比较 599040 次。局部对照中 `ref_last_256` 为 0.307 和 0.296，`ref_first_256` 为 0.102 和 0.127。改为散列表后，本轮两例都在 0.148 至 0.162 之间。前者是独立试验，未归档，不把两轮差额当作散列的净收益。
- [临时额度](../../docs/ReferenceWrites.md)使 `ref_cap_4` 恰好完成，耗时比 0.331 和 0.334。少一个普通字符的 `ref_cap_3` 在最后的段落收尾处回退，为 1.295 和 1.276。`ref_amplified` 的伪定义位于围栏内，为 1.124 和 1.089，峰值从 309303 增至 338136 字节。`ref_shadowed` 的较早定义含标题，较晚定义被误当候选，为 1.165 和 1.140。失败试写仍可能提前扩大结果区。
- `list_dash` 在首轮即完整写出，仍测得 1.091 和 1.068，换位 P10 为 1.015。`cross_links` 也不需要补写，为 0.882 和 0.872。两份程序还改变了链接写出的共用函数和编译布局。单靠语法覆盖或分配相同无法解释这些变化。
