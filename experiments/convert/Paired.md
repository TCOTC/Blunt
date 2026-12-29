# 双向转换的配对试验

在一台 Windows 主机上把两个 Rust 库链接到同一个驱动中，检验字节等价的改动。默认控制组复制候选快照，关闭 [Markdown 直接写出](Paragraphs.md)与 [HTML 直接导入](Blocks.md)的试写入口。通用解析器、输出预算和依赖保持相同。比较不同版本时，可在 `prepare` 指定 `--before` 和 `--source`，参数都指向含 `lib.rs` 的源码目录。固定使用当前项目锁定的依赖，只适用于兼容这些依赖与转换接口的快照。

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

[驱动](research/pairs.py)用 Cargo 构建锁定依赖，再用相同 Rust 编译器与发布优化参数编译两份源码。保留输入、源码、驱动、工具版本和程序摘要。`run --memory-only` 可先核对输出与分配。用 `--cases` 选择指定文件的主名，续测沿用第一次选定的集合和配对次数。变更选择时另建目录。

## 比较方法

[配对程序](research/paired.rs)在计时外先比对每篇完整输出。分配阶段还把候选 HTML 导入与强制建树的结果比对。拒绝行为由[真实文档](Documents.md)、[单元测试](tests)和规范样例独立核验。调用前准备原文，计入转换、写出和释放结果的成本。一组真实文档的单次调用按文件顺序处理整个集合，独立转换各篇。

- `memory.csv` 使用独立分配计数程序，记录分配次数、累计字节与同时持有的峰值。输入集合与基准准备阶段的内存另计。
- 各方向在独立进程内预热并按较慢一方校准重复次数，轮流先跑基线和候选。第二次反转样本顺序与首个执行方。采样前和运行中核对系统负载，超限会隔离整份记录。`summary.csv` 把候选用时除以基线用时，分别列出真实执行顺序、文件顺序、总体中位数及分位点。单轮差异、顺序反转和分位区间跨过一都应保留。
- [样本](research/inputs.py)有普通段落、标题中断、样式冲突、紧列表、引用式链接与 HTML 导入。`import_late_span` 和 `import_late_unknown` 的内部 CRLF 会在预检触发回退。对照真正的末尾回退时使用 `_lf` 结尾的样本，同时比较前置失败与可完整直接识别的版本。合成样本放大特定分支，真实文档的收益需另看。
- [跨解析器对照](../compare/README.md)使用独立引擎进程、运行时配置和计时口径。配对耗时比只能比较指定的 Rust 实现，不能折算成跨引擎排名。

## 边界样本

- `simple_early_*` 和 `simple_late_*` 中单独移动标题或紧列表可以完整命中。含 `_loose_` 的版本移动松列表，空行后的同类列表项使试写放弃。两端分别用[直接写出测试](src/simple/tests.rs)核对识别与等价。
- `import_code_list` 在有序列表内混合代码、显式段落和子列表。`_early` 与 `_late` 分别将首组或末组的代码闭标签写成大写，输入长度与期望输出相同。由[导入测试](src/markdown/simple.rs)独立核对两端回退及输出。
- 分配计数表示单线程请求，峰值为同时持有的字节数。批次耗时的分位点反映重复调用的平均值分布。配对程序监测整机忙碌率，单核抢占和频率变化仍会影响结果。
