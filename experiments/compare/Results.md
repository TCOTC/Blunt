# 同机对照记录

## 扩大逐对交集

[Blunt 与 pulldown](Pulldown.md)按逐字节相同的输入输出扩大到 51 篇文档。直接写出组的两轮耗时范围均低于 pulldown，带尖括号的通用组有 20 篇两轮耗时均高于 pulldown，其中 18 篇范围分离。实际观察与预筛的[消融结果](../convert/research/InlineWork.md)单列。

## 文末引用补写

[共同文档与模板](Comparison.md)记录 `43b0117` 的双轮核验及与 `a4af507` 的交替复测。`062` 的整篇转换时间明显缩短，`033` 的回退线索和单次慢调用另列。共同文档均命中直接写出，通用路径需扩大逐对交集核查。[Chrome 逐帧记录](ReferenceBrowser.md)区分交付字节、语义差异和转换异常。

## 引用块、围栏和前缀复用

[构建凭据](results/containers/source.json)对应 `a4af507` 的原生与 Wasm 转换器。Windows 11，Ryzen 7 7840H，逻辑处理器 `10`。沿用[采集和排除规则](README.md)。原生程序和 Node 适配器交付可保存的 UTF-8 HTML。按各引擎两轮批次每次用时的中位数比较，下列比值的分子为 Blunt，分母为同一输入最快的其他引擎。

- [共同文档](results/containers/documents/contrast.csv)来自[覆盖表](Coverage.md)中所有引擎输出均符合预期的交集。八篇中七篇的比值小于一。六篇来自本仓库，外部只有 markdown-it 的 `033` 和 markdown-rs 的 `062`。`006`、`033` 为 0.462、0.255，前者在两轮中最快对手不同。`062` 为 1.343，两轮都慢于 MD4C。见[核对表](results/containers/documents/checks.csv)、[原始记录](results/containers/documents/samples.jsonl)和[计时表](results/containers/documents/timing.csv)，144 次有效，26 次排除。
- [受控模板与预选文档](results/containers/html/contrast.csv)中，`lists_quotes`、`mixed` 对 MD4C 为 0.126、0.247。唯一比值高于一的是 `references`，对 MD4C 为 1.938，两轮耗时范围有重叠。见[核对表](results/containers/html/checks.csv)、[原始记录](results/containers/html/samples.jsonl)和[计时表](results/containers/html/timing.csv)，252 次有效，49 次排除。预选文档与共同文档有重合，两组分别采集，不能相加统计胜率。
- 两组核对表与 `09418f3` 的相应归档逐字相同。复用原采集器时，共同文档组发生一次 CPU 计数间隔不足，在写入样本前停止，从原项续测。采集中的每次完整测量均按同一条件筛选。程序及运行时指纹保持不变的 markdown-it 与 marked，跨次用时比在共同文档中为 0.65 至 1.43，在另一组为 0.75 至 2.87。测得的名次只描述本次运行。代码改动的收益另看[交换编译位置的配对试验](../convert/Paired.md)。

```powershell
$lab = 'experiments/compare'
$data = "$lab/results"
$run = "$data/containers"
python -B "$lab/paired_docs.py" "$data/coverage" --peer all --review "$run/documents"
python -B "$lab/compare_builds.py" "$data/documents" "$run/documents"
python -B "$lab/compare_builds.py" "$data/optimized" "$run/html"
```

### 共同文档的浏览器复测

Chrome 159 在同一页面[核对所有共同文档](results/containers/browser/verify.json)，Wasm 字符串、Wasm 字节、markdown-it 和 marked 均逐字节一致。按[浏览器口径](browser/README.md)，输入为 JS 字符串，返回可保存的 UTF-8 HTML 字节。三方的批均耗时中位数如下，单位为微秒，顺序为 Blunt、markdown-it、marked。

- `006` 为 17.7、57.0、66.1。
- `033` 为 18.0、95.2、97.5。
- `062` 为 107.1、289.7、411.9。

[计时表](results/containers/browser/timing.csv)由[逐批记录](results/containers/browser/samples)重算。额外的 Wasm 输入对照仅 `033` 有合格数据，字符串、预编码字节分别为 20.8 和 5.8 微秒。每项只在该前台会话短时轮换，不能推断冷启动、单次尾延迟或编辑器收益。[宿主记录](results/containers/browser/meter.csv)按时间连接两次计量，各次采样的前置与重叠窗口均位于同一计量段。[排除记录](results/containers/browser/excluded)保留负载未达要求的报告。最后一条命令要求转换器和构建脚本与 `a4af507` 对应，归档目录可另用绝对路径。

```powershell
$page = "$run/browser"
$samples = Get-ChildItem -LiteralPath "$page/samples" -File | Sort-Object Name | ForEach-Object FullName
python -B "$lab/browser/audit.py" --checks "$run/documents/checks.csv" --build "$page/build.json" --verification "$page/verify.json" --strict --meter "$page/meter.csv" @samples
python -B "$lab/provenance.py" verify "$run/source.json" --run "$run/html" --run "$run/documents" --run $page
```

## 同构建的完整转换与真实文档

[构建凭据](results/source.json)对应 `09418f3` 的转换器。Windows 11，Ryzen 7 7840H，逻辑处理器 `10`，沿用[测量方法](README.md)中的进程和整机负载筛选。原生与 Node 从 UTF-8 输入生成可保存的 HTML，按逐字节相同的样本比较。下列比值为 Blunt 批量每次耗时除以同组最快对手的耗时。单次延迟、工作集和负载另见各组计时表。

- [原定样本](results/optimized/contrast.csv)两轮的方向一致。`inline_tags`、标题、链接与行内代码的比值分别约为 0.18、0.21、0.21 与 0.39。`references`、`lists_quotes`、`mixed` 相对 MD4C 为 2.36、1.88 与 2.13。双语样本达到 2300.62 MiB/s，输入为 29,120 字节的重复模板。[计时表](results/optimized/timing.csv)包含 252 次有效采集，另有 57 次排除，见[原始记录](results/optimized/samples.jsonl)。
- [共同真实文档](results/documents/contrast.csv)由[覆盖核验](Coverage.md)的全引擎输出交集确定。[冻结语料](../convert/research/documents.tsv)里的 `001` 至 `005` 均来自 Blunt，全部命中直接写出，比值在 0.19 至 0.28 之间。同仓库的 `006`、markdown-it 的 `033`、markdown-rs 的 `062` 均回退，比值分别为 1.32、1.37 与 1.58。优先检查引用块、列表续行及星号列表后接引用式链接的情况。全交集偏向本仓库短文档，不宜推断外部文档的整体表现。[计时表](results/documents/timing.csv)包含 144 次有效采集及 80 次排除，见[原始记录](results/documents/samples.jsonl)。
- 两组按不同顺序独立采集。`005` 在原定样本中的 Blunt 两轮差幅为 78.63%，在共同文档中为 0.40%。`033` 在两组的批均约为 5.9 微秒，单次 P95 分别为 6.6 和 16.2 微秒。同机筛选仍需结合多轮结果判断尾延迟。
- [与初始构建的对照](results/change.json)显示输入和输出相同，Rust 与其他原生程序摘要变化。连程序和运行时摘要相同的 markdown-it 与 marked，跨次耗时比也分布在 0.29 至 0.76。优化归因另用[同进程配对](../convert/Paired.md)。

复核统计时在仓库根目录运行以下命令。源码核验在对应版本检出中执行，归档路径可以指向另一个工作树。

```powershell
$lab = 'experiments/compare'
$data = "$lab/results"
python -B "$lab/paired_docs.py" "$data/coverage" --peer all --review "$data/documents"
python -B "$lab/compare_builds.py" "$data/html" "$data/optimized"
python -B "$lab/provenance.py" verify "$data/source.json" --run "$data/optimized" --run "$data/documents"
```

## 早期归档范围

以下初始转换、规模组、解析诊断和前台浏览器数据来自构建凭据启用前的工作树。归档保留引擎文件摘要、输入输出核验与原始采样，可用[离线流程](README.md)重算统计。现行源码和浏览器页面已有变化，重新构建产生独立结果。历史记录只能标识当时的产物，无法由现行检出还原其完整构建输入。

## 初始转换

Windows 11，Ryzen 7 7840H，逻辑处理器 `10`，进程优先级低于正常。原生与 Node 使用同一份 UTF-8 输入，生成可保存的 HTML 字节。[核验表](results/html/checks.csv)中，受控模板和预先选定的真实文档在全部引擎上逐字节相同，边界探针单列。首次归档的 Blunt 只对无左尖括号的普通段落尝试直接写出，标题、列表和含标签的文档进入通用解析。对应[测量方法](README.md)、[引擎与版本](Engines.md)、[构建记录](results/html/build.json)和[原始采样](results/html/samples.jsonl)。

[计时表](results/html/timing.csv)来自 252 条有效记录，另有 81 次因负载或进程执行时间不足排除。预检 CPU 忙碌比例至多 42%，运行期间至多 45%，最忙阶段至多 55%，进程 CPU 时间至少占墙钟的 75%。各轮先独立热身，再采集批次与单次调用。反向轮次有助于观察漂移，同核抢占、频率、温度和即时编译仍可能影响结论。比值采用 Blunt 批量每次耗时除以对应对照的耗时，小于一表示 Blunt 较快。实际单次调用另看 P50 和 P95。

- [逐项对照](results/html/contrast.csv)中，短句、普通文本、双语、链接和行内代码的耗时分别是各自最快对手的 0.25、0.50、0.26、0.31、0.56 倍。双语片段达到 980.81 MiB/s，原文为重复模板拼成的 29,120 字节。这个速率只描述该样本。
- `inline_tags` 重复按键标签、强调和链接。Blunt 的耗时是 MD4C 的 4.36 倍、pulldown 的 1.82 倍。`references`、`lists_quotes`、`mixed` 对 MD4C 的耗时比分别为 2.29、2.15、1.89。`mixed` 没有左尖括号，需要独立排查标题、列表、引用和地址检查。其两轮比值为 2.70 和 1.40，方向一致，幅度波动明显。
- [冻结文档](../convert/research/documents.tsv)中，`doc_004` 是当时的 `docs/Streaming.md`。Blunt、MD4C、pulldown 的每次耗时为 15.71、10.56、17.22 微秒。Blunt 对 MD4C 的比值为 1.49，两轮均较高。对 pulldown 的比值由 1.11 变为 0.77，且单次调用 P50 分别为 25.0 和 22.1 微秒。`doc_001` 对 MD4C 也出现方向反转。`doc_005` 与 `doc_033` 的最快对手或相对差距不稳定。这批样本不足以给出真实文档的总体排名。

## 输入规模

[规模组](scaling.py)采用[初次 HTML 构建](results/html/build.json)的同一批引擎文件，[构建记录](results/scale/build.json)中 `blunt-compare.exe` 的 SHA-256 前缀为 `2c065bf5`。该版本只对受限普通段落直接写出，后续常用块优化需另测。[核验表](results/scale/checks.csv)中，每档计时样本的 HTML 均与独立预期逐字节相同。`ticks` 的围符宽度固定为 24。[MD4C](https://github.com/mity/md4c/blob/f9e5eb232b95b737373ae706648cb75bd259ed1a/src/md4c.c#L3072-L3115) 对宽度 32 的直接配对与前置未闭合反引号后的结果不同，这类边界探针单列。离线[归档测试](test_contrast.py)核对模板、采集顺序与原位重试，并从[原始记录](results/scale/samples.jsonl)重算[计时表](results/scale/timing.csv)、[逐项对照](results/scale/contrast.csv)与[增长表](results/scale/growth.csv)。

增长表在同一引擎内比较相邻档位。`round1`、`round2` 是各轮大档除以小档的耗时比。`time_per_byte_ratio` 将两档的中位耗时比除以实际输入字节比。以下比较模板重复 256 次与 1024 次的结果。

- `mismatch` 重复未闭合标记。输入增至 3.99 倍，Blunt 耗时增至 4.49 倍，各轮分别为 6.20 和 3.03 倍，每字节耗时的变化方向相反。最大档 Blunt 的耗时是 MD4C 的 5.99 倍，反映同一输入的实现差距。
- `refs` 与 `first` 均在正文后定义链接，只将共享定义从定义段末尾移至开头。Lute 每字节耗时分别增至 1.15 和 1.96 倍。[Lute 的引用查找](https://github.com/88250/lute/blob/v1.7.8/parse/linkrefdef_index.go#L28-L78)按定义顺序扫描，两组中独立编号仍随规模增加。最大档两组耗时分别为 49.13 和 44.63 毫秒，各自两轮的范围重叠。`first` 的增长率较高，最大档的中位耗时仍较低。有限档位不足以归因或证明渐近复杂度。

## 解析诊断

[纯解析](results/parse/contrast.csv)以 `pulldown-parse` 为分子。[用例核验](results/parse/checks.csv)先比较完整 HTML，再检查指定节点的结构计数。pulldown 消费事件，MD4C 分发回调，cmark、cmark-gfm 与 Comrak 创建并释放语法树。纯正文只检验文档根，结构计数不能还原文本和嵌套顺序。Blunt 的对照入口交付 HTML，不能用纯解析的时间差分解 Blunt 的渲染成本。

[采样](results/parse/samples.jsonl)中 140 条有效，30 次排除。[解析结果](results/parse/timing.csv)中 `doc_004` 的 MD4C 批量每次耗时为 5.43 微秒，独立单次调用 P95 为 10.8 微秒。进程峰值工作集包含启动、核验与预热，结束时私有字节包含常驻数据。增量分配用[双向转换配对试验](../convert/Paired.md)单独核对。

## 前台浏览器

Chrome 159 的[完整核验](results/browser/verify.json)覆盖相同输入的 Wasm 字符串与字节入口、markdown-it 及 marked。[批次记录](results/browser/timing.csv)中，从 JS 字符串到独立 HTML 字节，Blunt、markdown-it、marked 在 `doc_004` 的每次中位耗时为 47、103、205 微秒，在 `mixed` 为 1.40、6.20、9.46 毫秒。这是一次前台会话中的短轮换，包含跨界复制或编码，单次尾延迟、DOM 插入和编辑器响应需另测。

[输入接口](browser/README.md)独立比较同一 Wasm 实例。预编码字节在 `doc_004` 的批均耗时较短，在 `inline_tags` 较长。采集后通过[原始记录](results/browser/samples)对齐宿主时钟，另有[负载超标记录](results/browser/excluded)留作复核。采样窗口大于部分批次的持续时间，适合定位开销，尚不足以决定默认接口。
