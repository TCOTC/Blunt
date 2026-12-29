# 引用式链接的分配与重扫

[跨解析器对照](../compare/results/containers/html/contrast.csv)的 `references` 用两个文末定义重复生成链接，完整转换耗时比 MD4C 为 1.938，比 pulldown-cmark 为 1.235。两组跨轮范围均有重叠。Blunt 遇到首个显式引用即转交通用解析，后者在创建事件迭代器时已建好首遍节点。先定位峰值来自哪里，再单独检验避免整篇建树能否降低用时。

## 首遍分配

同一份[输入与预期 HTML](../compare/corpus.py)来自[核对表](../compare/results/containers/html/checks.csv)。只在定义后补 LF，所有版本仍输出相同的 26368 字节。Windows 11、Ryzen 7 7840H、Rust 1.101.0、x86_64-pc-windows-msvc、发布优化、单任务依次运行。本次测量当前线程的分配计数，耗时、进程驻留集和内存带宽另测。

- [原始记录](research/reference_trace/growth.csv)中，每个版本在[首遍](https://github.com/pulldown-cmark/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/firstpass.rs)结束时均有 4865 个节点，包含[占位节点](https://github.com/pulldown-cmark/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/tree.rs)。节点宽 48 字节。此输入范围的初始容量为 ⌊N/32⌋，N 是传给解析器的 UTF-8 字节数。本机构建在数组满时容量翻倍。
- 原模板长 15908 字节。容量从 3976 增到 7952 时，还有 217036 字节在用。计数器先看到新申请，再看到旧数组释放。峰值 217036 + 7952 × 48 = 598732，释放旧数组后降到 407884。与[独立配对构建](research/results/breaks/memory.csv)中该模板的峰值一致。
- 长度 19487 时初始容量为 608，扩到 4864 后仅差一项。再扩到 9728 时峰值为 263239 + 9728 × 48 = 730183。长度 19488 时初始容量为 609，扩到 4872 即可容纳全部节点，末次扩容时峰值为 146696 + 4872 × 48 = 380552。相邻的 19486 和 19489 字节输入分别留在原有区间。

这里的峰值与节点数组的扩容时刻一致。填充空行改变了输入长度、初始结果区和额度，不能用它替代同输入的实现对照。若改动后首遍节点数、初始预留、扩容形式或峰值归属改变，应重新检查推导。

## 累计申请与输入长度

仍只考虑在同一模板末尾补 LF。按[首遍分块和行内候选](https://github.com/pulldown-cmark/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/firstpass.rs)，每段有一个段落节点，两处显式引用各有四个括号与两个文本节点，代码跨度有两个反引号候选与一个文本节点，其余三段非空文字各占一个节点。空行终止段落，末尾定义和额外空行都不增加节点，故连占位节点共 L=1+19×256=4865。

沿用[记录](research/reference_trace/growth.csv)中的容量规则和计数器口径，初始容量 C=⌊N/32⌋，数组满时容量翻倍，增长 g 次。只计节点数组截至首遍结束的所有申请，再加[结果区](src/lib.rs)的初始申请，合计 A。由 C·2^g≥L 和 N≥32C 得

```text
A = 48C·(2^(g+1)−1) + N + 8
  ≥ L·(96−16/2^g) + 8
  ≥ 389208
```

节点数组单独最少需 233520 字节，结果区要容纳 26368 字节。不能把两者相加当成可达的累计申请量。前者只申请一次且恰好装满时要求 C=4865，后者初始容量恰好装满时要求 N=26360，两者对同一 N 不相容。模型取 N=155680、C=L、g=0 时 A 达到上式下界，结果区已足够。这个等号只属于上述两项。计数器还记录其他临时结构及后续申请，整次转换的下界是否可达须另证。原模板不补空行时 N 已固定，不能借改变输入长度降低同输入对照的成本。

已记录的 N 从 19487 增至 19488 时，节点数组累计从 904704 降为 438480 字节，减少 466224。整次累计从 1047561 降为 581340，减少 466221。二者相差三字节。原始记录没有逐项标识结果区的后续扩容，不能仅据此归因。A 是累计申请的子项，不代表峰值或实际访存。[Rust 的 Vec 接口](https://doc.rust-lang.org/std/vec/struct.Vec.html#guarantees)不保证固定增长策略。

首批记录令 F 为 `first_pass` 的 `total`，T 为 `final_total`。在结果区需变大一次时，记录均满足 `F−A=10676` 和 `T−F−2(N+8)=73696`。若其他申请量保持不变、结果区不足时恰好翻倍一次，则预测 `T=A+84372`，仅当 `N<26360` 时再加 `2(N+8)`。

追加验证取 N=26359 和 26360，两者节点容量相同。实测 T 分别为 756033 和 703300，与上述预测一致。[构造检查](tests/reference_summary.rs)的 N=155680 输入在本机也保持相同 HTML。[观察记录](research/reference_trace/growth.csv)确认此时初末容量均为 4865，全程没有节点扩容。初始两次申请合计 389208，整次累计为 473580，符合预测。峰值 454220 出现在首遍之后。此模型依赖当前结果区预留策略、分配器计数口径和特定输入族。

## 复核

从仓库根目录执行。使用 Python 3.12 以上版本，先备齐[依赖](Cargo.lock)和本地 Git 提交。使用新目录，若 Cargo 注册表缓存路径不同，给准备程序加 `--cache` 指向含 `.crate` 文件的目录。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$lab = 'experiments/convert/research'
$work = '.tmp/trace-references'
python -B "$lab/reference_trace.py" $work --source 4cac2cc
cargo run --release --locked --offline -j 1 --manifest-path "$work/convert/Cargo.toml" --target-dir "$work/target" --example reference_trace > "$work/growth.csv"
```

[准备程序](research/reference_trace.py)从 `--source` 读取 `convert/src`。清单、锁文件、观测代码与语料来自本次检出。按锁文件摘要和源提交核对 pulldown-cmark 0.13.6、allocation-counter 0.8.1 的本地压缩包，仅在新目录的副本中插入观察点。以临时锁文件和路径依赖构建，保留上游原有节点追加操作。

[观察点](research/reference_trace/observe.rs)使用固定长度的线程局部数组，读取同一层 [AllocationInfo](https://docs.rs/allocation-counter/0.8.1/allocation_counter/struct.AllocationInfo.html)。[核验程序](research/reference_trace/reference_trace.rs)在同一构建中分别关闭与启用采集，核对完整 HTML、分配统计及结束净值，在转换后输出 CSV。每对 `before`、`after` 必须只多一次申请，累计量增加新数组大小，净值增加两数组之差，峰值取既有峰值与原净值加新数组大小的较大者。发生节点扩容的样本中，末次扩容须确实提高峰值并达到全程峰值。零扩容样本单独核对初始申请与容量。

## 真实文档边界

[冻结文档](Documents.md)的 `062` 各显式引用只用一次，显示文字包含行内代码，文末若干定义间有空行。`013` 有简写重复命中，`016` 在定义前后混用大小写，`022` 在列表中使用多键简写。`063` 至 `065` 包含图片、嵌套或原始 HTML。上述文档中只有 `062` 进入本轮[全部引擎字节交集](../compare/Coverage.md)。需分别检查显式引用的收益、未命中时的回退与整篇语义差异。
