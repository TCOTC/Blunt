# 首轮行内观察的预筛成本

在 [行内观察报告](InlineTrace.md) 已核验的基线目录上执行。要求 Text 和反引号观察均使用原逻辑。[核算脚本](inline_work.py) 复用同目录 inline_trace 的收据校验与事件读取。原文保留 UTF-8 字节。脚本不启动转换器。

~~~powershell
$lab = 'experiments/convert/research'
python -B "$lab/inline_work.py" .tmp/inline-trace --expect "$lab/results/inline/work.json"
~~~

work.tsv 按文档分列，work.json 保存汇总、被略过的含反引号区间、脚本及输入报告与表格的摘要。带 `--expect` 可复核归档的 work.json。成功文档按是否进入准备阶段和是否存在候选拆组，拒绝与控制只列在表内。组名 old、extra、candidate 来自原报告。decision 依据通用入口实际收到的切片及完整标签判断，两种分组可能不同。

## 统计口径

- first 是首轮在 restart 之后寻找首个反引号。runs 是 Text 与 Code 观察，run_span 累计传入区间长度。inner 只统计其中 memchr2 的调用与有效搜索跨度，包含首个命中，未命中则到片段末尾。反引号串宽、转义回看和跨尖括号的逐字节判断另计。各次调用独立计数，不能把重叠区间当成不重复的原文字节。
- 全局预判在 prepare 的每个左尖括号后查找下一个尖括号，直到 token 首次接受。global_added 计增加的搜索，token 计尝试次数和候选切片总长。先遇另一个左尖括号也尝试一次，随即拒绝。hit 是相对 prepare 切片的首个有效标签起点。缺少合格标签时 global_saved 计可免去的首搜与观察。若前缀先报错，仍计 prepare 增量，省去量为零。
- 逐事件判断保留首搜与全部 Code。非空 Text 的原文首字节为反引号或左邻为左尖括号时保留观察。text_guards、first_reads 和 left_reads 分别计判断次数及按短路顺序读取的字节，text_saved 计可免去的观察。omissions 按文档、首轮 finish 序号和相对 restart 的半开区间列出被略过且含反引号的 Text。若同一域出现隐藏标签或新增遮罩，则停止核算。这里没有把两种预筛叠加。
- 仅重建第一轮。当前换行改写不缩短原文，等长改写保留反引号和尖括号位置。若主解析输入长度改变、第一轮为投影或原始开关与首个反引号不符，脚本拒绝按原文重建。若换行语义、标签表语法、事件合并或上游 Text 来源改变，应重新核实模型。

## 冻结轨迹的对照

从 `43b0117` 和 `f8164ef` 分别重建，两版的[逐篇计数](results/inline/work.tsv)相同。[复核摘要](results/inline/work.json)绑定后者的观测程序和轨迹。成功组原有 7497 次 runs，传入 235787 字节，其中内部搜索 9097 次、235185 字节。下列各项独立计量，不能相加换算成净流量或时间。

- 全局预判可省去 28 次首搜、9882 字节，以及 4616 次 runs、134444 字节，其中内部搜索 5688 次、134105 字节。另增 1020 次搜索、20117 字节及 1020 次 token 尝试、21137 字节。
- 逐事件判断可省去 6337 次 runs、218807 字节，其中内部搜索 6706 次、218715 字节。新增 6347 次判断、6344 次首字节读取和 6331 次左邻读取。保留全部首搜。区间缩短不代表减少了等量实际读取，短事件分支成本须单独观察。
- 被略过的 19 个含反引号区间均可追溯到代码块。015 是缩进代码块，035、040、041、048、055、060、066、067 是围栏。055 和 060 的区间从 CRLF 中的 LF 开始。066 和 067 的长示例同源。即使保守恢复全部遗漏区间，逐事件方案的 runs 参数总长由 16980 增至 32046 字节，仍低于全局预判的 101343 字节。这只衡量反例对统计结果的影响。

## 方法依据与可推翻条件

[Langdale 与 Lemire 的 simdjson 论文](https://arxiv.org/pdf/1902.08318#page=8)与[结构分类实现](https://github.com/simdjson/simdjson/blob/v3.9.4/src/generic/stage1/json_scanner.h)区分潜在结构起点与字符串内部位置，再按[结构索引](https://github.com/simdjson/simdjson/blob/v3.9.4/src/generic/stage1/json_structural_indexer.h)交付后续判断。可迁移的是先保留必要候选、另计分类与消费成本。Markdown 的等宽反引号、嵌套作用域、自动链接和重放可使同一字节在不同事件中承担不同角色，无法直接用 JSON 的字符串掩码推断区间可忽略。这里比较一个全局布尔判定与现有事件边界，未测量建立全篇结构索引的代价。

[memchr 的 Two-Way 子串搜索](https://github.com/BurntSushi/memchr/blob/9a179612d1a534ccd33546b9b21b44cc4ab3dfa6/src/arch/all/twoway.rs#L47-L65)可以先筛候选，[预筛状态](https://github.com/BurntSushi/memchr/blob/9a179612d1a534ccd33546b9b21b44cc4ab3dfa6/src/memmem/searcher.rs#L855-L978)按搜索过程累计尝试次数和跳过距离，收益过小时停用。可借鉴的是同时记录分派次数和有效跨度，并在密集反例上复核。该状态属于 memmem 的特定搜索路径，不能假定单次 memchr2 自带跨事件的自适应策略，也不能把库内阈值当成 Markdown 的判据。

全局预判的充分条件是隐藏标签必经完整 token。逐事件判断还依赖所有可能出现隐藏标签的域都不会丢失反引号。代码块反例已经否定对任意 Text 的强命题。自动链接、转义拆串、显式折叠、表格重解、投影及错误排空须按实际轮次做独立差分。出现同域遗漏、首错或预算变化时停止该方案。两种预筛的净收益都要由无仪表的完整转换和分配复测决定。

## 首轮全局预判未采纳

在 Windows x64、Rust 1.101.0、逻辑核 10 对比 `f8164ef` 和[预判补丁](results/gate/gate.patch)。仅在首轮原文找不到受支持标签时跳过反引号观察，重放仍按每轮原文或投影检查。两种链接位置各测正反序，以下依次为[原位](results/gate/ab/summary.csv)和[换位](results/gate/ba/summary.csv)按真实源码逐对计算的候选耗时除以基线耗时的中位数。换位表的原始方向相反，须在求分位数前换回。

- `real_forward` 为 0.97186、1.04941，换位后 32 对中 26 对较慢。[原位分配](results/gate/ab/memory.csv)和[换位分配](results/gate/ba/memory.csv)按源码对齐后一致。整组分配从 1061 降至 1004 次，累计申请少 15104 字节，线程内同时持有的峰值仍为 216905 字节。
- 022 跳过 287 次观察，新增 3 次搜索，耗时比 0.92062、0.97876，分配少 4 次、1920 字节，峰值保持 94024 字节。061 跳过 70 次，新增 12 次搜索，耗时比 0.97001、0.99733，两次 P10 至 P90 都跨一。该篇少一次分配，峰值从 35840 降至 35712 字节。搜索量见[逐篇核算](results/inline/work.tsv)。
- 保留观察的 020、031、056、065、066、067 分配不变，原位均较快、换位均较慢。065 围栏里的 em 触发保留，耗时比仍从 0.94873 变为 1.03037。完全绕开预判的 `cross_inline_code` 为 1.00041、1.04157。构建现场的普通 inline、split_text 和 link 对象码及所选直接调用点相同，换位后两侧这些函数入口的模 64 余数也分别相同。最终地址、其他调用者及系统负载仍可变化，不能把时间差归给某个函数或入口对齐。

保留基线。分配改善可复核，整组耗时随换位翻向，停止推广这项全局开关。后续仅在独立方案能保住输出、首错、重放，并在换位复测中维持整组收益且保护样本无稳定回退时再考虑采纳。

在仓库根目录执行。第一条 Python 命令仅需归档即可复算。后续命令从本地提交恢复候选，核对源码及驱动收据。重新验证输入须另提供[配对准备](../Paired.md)生成的 inputs 目录，复查实际机器码需保留原程序和对象库。

~~~powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$lab = 'experiments/convert/research'
$gate = "$lab/results/gate"
python -B "$lab/mirror.py" "$gate/ab" "$gate/ba"
$stage = ".tmp/gate-$([guid]::NewGuid())"
New-Item -ItemType Directory -Path $stage | Out-Null
git -c core.autocrlf=false archive -o "$stage/base.zip" 'f8164ef:experiments/convert' src
Expand-Archive -LiteralPath "$stage/base.zip" -DestinationPath $stage
git -c core.autocrlf=false apply "--directory=$stage" "$gate/gate.patch"
python -B "$lab/source_identity.py" "$gate/ab" --before f8164ef --source "$stage/src" --driver . --replay-eol
python -B "$lab/source_identity.py" "$gate/ba" --before "$stage/src" --source f8164ef --driver . --replay-eol
~~~
