# 行内观察与重放

在 Blunt 根目录执行。按[文档恢复说明](../Documents.md)准备冻结原文和首轮 HTML。下例从 `.tmp/recovered-documents` 读取 `inputs` 和 `current`，每次选择新输出目录。依赖缓存须匹配归档的 `Cargo.lock`。计数副本有额外分配，只用于语义和工作量复核。

~~~powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$driver = "experiments/convert/research/inline_trace.py"
$out = '.tmp/inline-trace'
python -B $driver prepare $out --corpus .tmp/recovered-documents --revision f8164ef81051206155d2661d4c9b4e919fdfcd15
cargo test --manifest-path "$out/Cargo.toml" --locked --offline --lib -j 1 --target-dir "$out/target" inline_trace::frozen -- --ignored --exact --test-threads=1
python -B $driver report $out --expect experiments/convert/research/results/inline/summary.json
~~~

[准备器](inline_trace.py)用[来源核验](source_identity.py)读取完整提交。去掉 `--revision` 时使用工作树，可用 `--crate` 指定另一个转换库副本。源码、锁文件、清单和计数程序统一用 LF，原文及预期 HTML 保留原字节，按清单核对长度与摘要。[测试](inline_trace.rs)逐篇调用 `to_html`，完整输出或首错和独立控制全部符合预期后才生成 trace.tsv。报告核对 receipt.json，生成 documents.tsv、passes.tsv 和 summary.json。复算原构建时将版本换为 `43b011736e19c604a395a7c6b5eeaccd314d1c0b`，另选目录，把 `--expect` 改指 `prior.json`。跨版本比较先核对两侧 `receipt.json` 内的冻结清单及 `cases/` 文件摘要，再用 `--match-trace` 指向旧 `trace.tsv` 逐字节比较事件记录。另存的前缀错误对照与源码摘要分别检查。

## 计数口径

- documents.tsv 按文档记录主 Parser 构造 main、换行探测 break、样式投影 style、普通重放 retry、占位重放 placeholder、定义保护 prior 与 visibility、原定义恢复 definitions。各自的 bytes 是实际传给构造函数的输入长度。generic 记录进入通用入口的长度，不能再与 main 相加。首次进入 resolve 计入 first，已有主 Parser，之后重新进入的尝试计入 replay。控制样本按 control 单列。
- prepare 之后可能因前缀渲染错误直接返回，此时已有 main，尚未进入 restart 与 resolve。prefix.tsv 单独记录 `[x](z:z)` 后接空行与 `<q>` 的 Destination，按 trace.tsv 的列序追加读取，验证 prepare 等于 restart 加 prefix_error。--match-trace 保持原冻结轨迹与原有控制的逐字比较。新增前缀控制由 summary.json 独立记录摘要。
- passes.tsv 按每次 resolve 记录正文范围、是否投影和反引号观察。trace.tsv 的 text、code 两列参数是当轮 runs 的起止字节，半开区间包含定界符或原文转义，重复传入逐次累加。容器事件只计次数。区间长度不能推算硬件读取、分配或耗时。每个含 runs 的 finish 范围计一次 scopes，hidden 表示触发隐藏标签求解，shield 表示实际添加遮罩。对应的 scope_bytes 计该范围全部 runs 的区间长度。
- first_by_group 只统计进入首轮观察流程的成功文档。old 根据左尖括号、可选斜线和连续 ASCII 字母排除元素表、code 及 br。extra 进一步排除未出现表内名称后接 ASCII 空白或右尖括号的文档。其余归入 candidate。分组依据完整原文，命中范围取实际调用。更改标签语法、事件来源、重试或解析器版本时重审这些条件。

## 基线及限制

[原构建](results/inline/prior.json)对应 `43b0117`，[修复后构建](results/inline/summary.json)对应 `f8164ef`。清单、原文、预期 HTML、完整事件记录、前缀错误控制、[逐篇](results/inline/documents.tsv)与[逐轮](results/inline/passes.tsv)计数均相同。[预筛成本](InlineWork.md)另算新增查找和可省去的区间。

两版中，成功组主 Parser 入参累计 422327 字节。049、065、066、067 的换行探测合计 32798 字节。成功组反引号观察累计 235787 字节，其中 old 和 extra 合计 134444 字节。020、023、029、031、056 出现隐藏标签，相关范围累计 3297 字节。全部冻结文档的遮罩和冲突重放为零。050 单列，主 Parser 入参 3156 字节，观察跨度 1974 字节，首错 Destination。

冻结组未触发投影中的自动链接地址恢复。正控制会重放，但使用普通链接。即便修复自动链接后轨迹相同，也须单独核对含反引号和原生脱字符的 URI、邮件地址、重放后才成立的链接及额度首错。冻结统计不能替代这些回归。
