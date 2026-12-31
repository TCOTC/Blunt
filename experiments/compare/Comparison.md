# 文末引用补写后的完整转换

预选组和共同组有四篇重合，不能相加统计胜率。九引擎共同文档中有六篇来自本仓库，不能据此推算一般文档的排名。[本轮构建](results/references/source.json)的 Blunt 在共同组逐篇批均中位耗时最低。与旧版交替复测，只有 `062` 的新旧轮值范围完全分离。`033` 同轮均变慢，仍需复测。

[Chrome 核验](ReferenceBrowser.md)另按字符串与字节入口确认相同输出和流式定稿轨迹。

## 比较范围

- [核验表](results/references/html/checks.csv)包含[受控样例](corpus.py)、预选文档和边界检查。计时只取 `common` 中的十个模板或短例和 `document` 中的 `001、004、005、033`。其余样本即使输出一致也不计时。`reference` 是边界检查，`references` 才是重复引用模板。
- [共同文档](results/references/documents/checks.csv)从[历史覆盖表](Coverage.md)取交集，再由本次程序逐篇核验原文与 HTML。历史清单含 69 篇，`050` 预期返回 `Destination`，其余成功样本中八篇在所有引擎逐字节一致。八篇中已包含全部预选文档。
- [差异分类](Engines.md)只作诊断。表格样例中 MD4C 的布局换行不同，受限签名相同。cmark 写成普通段落，签名不同。`separate_keys` 的交叉标签与 `literal_code` 的代码内嵌套都超出签名范围。`scheme` 中 Blunt 按预期拒绝 `z:z`，其余引擎输出 HTML。该项与 `050` 分属不同语料，地址策略单列。

## 共同文档

Windows 11，Ryzen 7 7840H，逻辑处理器 10。A 为旧版 `a4af507`，B 为新版 `43b0117`。[双轮列](results/references/documents/contrast.csv)取 B 的 Blunt 除以合并耗时最短的其他引擎。六轮列取同一引擎 B 除以 A，按 AB、BA 交替，每轮为每篇每个引擎另起进程。每批总用时除以实际调用次数得到批均。各轮先取批均中位数，再取各轮结果的中位数。比值小于一表示分子用时较短。

|[原文](../convert/research/documents.tsv)|双轮 B / 最快对手|六轮 Blunt B/A|六轮 MD4C B/A|复核重点|
|---|---:|---:|---:|---|
|001 Ortok 接入|0.229|0.991|1.090|短列表与行内代码。AB、BA 方向相反。|
|002 项目范围|0.246|0.975|1.010|列表与行内链接。新版四轮较慢，合并中位数却略低。|
|003 当前进度|0.342|0.922|0.970|链接密集。双轮 Blunt 轮值相差 92%，最快对手从 MD4C 换为 pulldown。|
|004 流式解析|0.279|0.991|1.009|代码跨度和列表。批均接近，单次 P95 从 3.70 升至 5.38 微秒。|
|005 研究流程|0.186|0.995|0.923|短列表。新版最大轮值约为最小值两倍，分开看 AB 和 BA 均略慢。|
|006 归档说明|0.424|0.951|0.896|引用块和围栏。控制组降幅更大，旧侧 MD4C 有两次排除。|
|033 markdown-it 贡献指南|0.254|1.101|0.986|列表续行。新版同轮均较慢，整体范围重叠。|
|062 markdown-rs 行为准则|0.335|0.282|0.980|宽间距星号列表和文末显式引用。换序与删轮后方向一致。|

六轮仍用原交集，只测 Blunt、pulldown 和 MD4C。新版每篇最慢的 Blunt 轮值均低于同篇两个对手最快的轮值。除 `062` 外，旧版也有这一表现。只有 MD4C 程序跨侧相同，pulldown 与 Blunt 同属变化的 Rust 程序。

- `062` 的 Blunt 从 21.98 降至 6.20 微秒，按原文字节换算从 236 升至 837 MiB/s。AB、BA 耗时比分别为 0.279、0.285。逐一删除同一轮的两侧记录后为 0.277 至 0.287。两侧 Blunt 均无排除。最后两轮各引擎普遍变快，且该篇在新版正逆轮边界连续出现。Blunt 单次 P95 从 36.33 降至 10.88 微秒，MD4C 却从 20.05 升至 33.73 微秒。尾部对运行窗口敏感。
- `033` 的吞吐从 997 降至 906 MiB/s。删任一轮后耗时比仍在 1.052 至 1.150。该篇旧版已能完全直写，列表与引用阶段记录的分配均未变。优先反转先跑的一侧，再单独检查列表续行与共享链接写出，保留回退线索。

### 同一文档的相邻复核

保留原有双轮和六轮全部合格记录。另用[相邻批次](results/rotation/adjacent/adjacent.py)轮换同一对 Blunt 程序，固定 `033`、对照 `002` 和正控制 `062`。按全部排列轮转文档，每次预热后交替执行 ABBA 和 BAAB，同窗口两侧调用次数相同。每个四批组取 B 总时间除以 A 总时间，按窗口和独立启动分别取中位数。进程 CPU 分别核完整窗口和实际计时段。时钟分辨率限制了极短批次归因。[原始窗口](results/rotation/adjacent/windows.jsonl)保留 18 个合格窗口和 4 次负载排除，窗口内的批次共享进程。

`033` 各窗口耗时比为 1.016 至 1.034，中位 1.025。`002` 也在 1.005 至 1.028 之间，中位 1.020。两个输入都能直接写完，证据尚不足以归因于 `033` 的语法或特定布局。`062` 为 0.244 至 0.272，中位 0.247。与六轮结果的差距提示观察窗口影响幅度。离线复算核对[当时的原文核验回执](results/rotation/adjacent/review.json)和各次排除，不能重新证明实际运行的二进制和每次调用的输出。

## 受控样例与反例

- [模板与预选组](results/references/html/contrast.csv)中 Blunt 各项批均中位耗时也低于最快对手。预选文档的最快对手在两轮之间逐篇都发生了变化。`033` 在[预选组](results/references/html/timing.csv)和[共同组](results/references/documents/timing.csv)使用同一程序、原文与 HTML。预选组批均更低，单次 P95 却为 11.095 微秒，高于共同组的 1.895 微秒，也高于同场 MD4C 的 5.800 微秒。预选组第二轮出现连续慢调用，整段负载仍达标。
- `plain` 重复英文段落，Blunt 吞吐为 1633 MiB/s。标题、链接、列表、引用块和围栏组合的 `mixed` 为 340 MiB/s，两轮批均相差 85%。按原文大小换算的吞吐受标记密度与输出量影响。两者都来自模板，不能代替自然文档。
- `references` 的大量段落反复使用相同定义，`062` 的每个键只用一次。前者 Blunt 对 MD4C 耗时比为 0.331，分别排除一次和三次。Blunt 的进程峰值工作集仍略高于 MD4C。旧[容器记录](results/containers/html/contrast.csv)中这个比值为 1.938，采集驱动与对手程序均有变化。[同一输入](../convert/research/inputs.py)的 `cross_references` 在[独立分配实验](../convert/research/results/references/memory.csv)中测得引用补写前后峰值从 598732 降至 47896 字节。

## 命令行尾延迟反例

`033` 在 Chrome 只做了输出核验。下述耗时来自[原生对照](Comparison.md)。[汇总程序](report.py)将同组 Blunt 两个有效进程各 51 次 `single_ns` 合并，按 `inclusive` 计算 P95。升序从一计数，取第 96 项的 5% 加第 97 项的 95%。

- [预选组](results/references/html/samples.jsonl)两轮各自的 P95 为 1.60 和 11.20 微秒。合并时相邻两项为 11.00 和 11.10，得到 11.095 微秒。第二轮第 24 至 42 次连续达到 10.5 至 11.9 微秒。任删一次，剩余 101 次的 P95 仍为 11.00 或 11.10 微秒。
- [共同组](results/references/documents/samples.jsonl)两轮各为 1.90 和 1.60 微秒。合并时相邻两项为 1.80 和 1.90，得到 1.895 微秒。两个组的单次中位数均为 1.70 微秒。

保留各组原始 P95，另列每轮分位和慢调用的连续区间即可定位聚集现象。整段 CPU 记录无法说明单次变慢的原因。避免跨组拼接、按轮平均分位或只删除慢调用。

## 路径归因

[路径计数](../convert/Documents.md)显示，`062` 原先保留前 695 字节，列表改动后保留 4799 字节，文末定义补写再省去最后 644 字节的[通用建树和事件转换](../convert/src/lib.rs)。补写需要撤回 44 字节。两个阶段的[同进程换位试验](../convert/Paired.md)都复现了局部收益。扫描、分配、查表和写出同时变化，全部降幅无法单独归给建树，两个阶段的计时比也不能相乘。覆盖更广的 `real_forward` 配对分位范围仍跨一。

## 复算

[共同组原始记录](results/references/documents/samples.jsonl)有 144 个有效位置，另排除 10 次。[模板与预选组](results/references/html/samples.jsonl)有 252 个有效位置，另排除 32 次。[轮换顺序](results/rotation/turns.jsonl)对应的[旧记录](results/rotation/before/samples.jsonl)与[新记录](results/rotation/after/samples.jsonl)各有 144 个有效位置，分别排除 6 和 4 次。每个位置保留首次通过[负载筛选](README.md)的结果。单次 P95 合并有效轮的单次调用。工作集取各有效进程峰值的最大值，私有字节取测量结束时各进程读数的中位数。两者均含运行时成本，不能替代转换器内部分配峰值。

在含归档的 Blunt 检出根目录用 Windows 运行。先校验历史归档与轮换指纹，再从记录重算。对应检出的源码与构建凭据按[构建说明](README.md)独立核对。旧侧用 `a4af507`，新侧用 `43b0117`，向各自的 `provenance.py verify` 传入归档中 `source.json` 和采样目录的绝对路径。

```powershell
$lab = 'experiments/compare'
$run = "$lab/results/references"
python -B -m unittest discover -s $lab
python -B "$lab/paired_docs.py" "$lab/results/coverage" --peer all --review "$run/documents"
python -B "$lab/contrast.py" "$run/documents"
python -B "$lab/contrast.py" "$run/html"
python -B "$lab/rotation.py" "$lab/results/rotation"
python -B "$lab/review_adjacent.py"
```
