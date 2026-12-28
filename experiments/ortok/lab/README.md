# 笔记写入隔离试验

假设新建空段落只写一次正文，再按连续范围设置粗体与斜体，可以降低分段写入成本。保持事务、行投影和历史记录。文本、格式、选区、撤销重做或保存重开出现差异时停止采纳。

## 对照

[准备脚本](prepare.mjs)从同级 Ortok 的 `281160d` 导出笔记包到 Blunt 的 `.tmp/ortok-lab`。[插桩](probe.rs)仅作用于副本。用 PowerShell 在本目录执行 `./run.ps1 -Benchmark`，依赖 Git、tar、Node.js 和 Rust。新结果写入 Blunt 的 `.tmp/profile.csv` 与 `.tmp/memory.csv`。

- clipboard 和 stream 接收相同文本分片，计入收集源文、解析、转换与模型提交。前者生成剪贴板数据，后者用 [Composer](../../emphasis/src/styled.rs) 输出纯文本和样式范围，直接提交。paste 使用既有完整 Markdown 粘贴。
- metadata、direct、split、merged、ranges 使用预构造的等价输入，分别测元数据粘贴、直接提交 Slice、一次写正文后逐段标注、合并连续标注、直接提交范围。write 为正文与标记写入，other_edit 为其余编辑，projection 为行投影，commit 为 Loro 提交。总耗时还含校验与历史记录等，单位纳秒。
- [行为测试](check.rs)比较重开后在字符边界继续输入、并发编辑并按相反顺序合并快照、无效范围及非空目标。[计时试验](profile.rs)逐轮检查文本、样式、选区、变更范围和撤销重做。

## 结果

Windows x64，Ryzen 7 7840H，rustc 1.101.0。轮换执行顺序，跳过预热。[初测](profile.csv)、[复测](repeat.csv)及[独立重跑](final.csv)中，mixed64 的 stream 相对 clipboard 中位耗时降低约 56%，短句降低约 29% 至 38%，稀疏样本降低约 10% 至 15%。预构造对照中，合并连续标注贡献了密集样本的主要收益。

[独立内存测量](memory.csv)以 allocation-counter 统计当前线程从接收分片到提交返回的分配，独立于计时进程。mixed64 的净堆分配峰值中位数从 1456838 字节降到 700760 字节。文档初始化、其他线程及界面内存另计。

适用范围为单个新建空段落的粗体与斜体。输入法、非空选区、段落以外的结构及真实界面延迟待验证。

## 定稿对照

`./run.ps1 -Compose` 用同一份隔离模型交替运行排序与[线性定稿](../../emphasis/Compose.md)，结果写入 Blunt 的 `.tmp/ortok-compose.csv`。[试验](compose.rs)按空格分片，parse_ns 计接收到定稿，total_ns 再计入范围提交和临时结果释放。每轮在计时外核对文字、格式、选区和撤销重做。

[多进程复测](compose.csv)中 linear=true 为线性实现。深嵌套的总耗时中位数由 516 降至 363 微秒，各次运行均改善。混排解析由 32.3 降至 26.5 微秒，总耗时约 1.61 毫秒。短句、稀疏和混排的总耗时未见稳定改善。

构建后在本目录重复执行 `../target/release/examples/compose.exe 512`，按进程和样本取最近秩分位数。[加长复测](tail.csv)中深嵌套总耗时 P99 的进程中位数从 919 降至 722 微秒。短句方向不一。稀疏样本解析 P99 从 128 降至 103 微秒，总耗时 P99 却从 1.54 升至 1.61 毫秒，各进程方向一致。需隔离模型提交与分配器影响后再评估稀疏路径。
