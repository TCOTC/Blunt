# 2026-12-31 研究交接

收尾验证对应 `ed59ee1`，分段实验归档在 `ea6e54c`，编辑与宿主实验在 `62e850f`。接续时先在 Blunt 根目录运行 `git status -sb` 和 `git log -1 --oneline`，以当前检出为准。前轮交接见 `git show 43b0117:docs/Handoff.md`。主线程按负载串行安排编译、批测和计时，各岗先复核存量。下述实验均有独立的版本边界。

## 已完成

- [自动链接](../experiments/convert/Ticks.md)恢复投影后的地址字节。[样式处理](../experiments/convert/Styles.md)先修复转义波浪线和显式代码，再统一原生装饰与裸标记的后文范围，完整保留同字符连续串。`*~a*b~ <u>~</u>` 曾生成交叉的 em 与 del，`*a****b**c <u>~</u>` 曾多出 strong。正式回归在 37192 次组合中逐字一致。
- [编辑实验](../experiments/convert/Edits.md)在等值定义更新时保留读者，并支持整次成功后按需借用 HTML。1024 段同值样本单步分配由 27938 降至 1314 字节，初始化至更新的峰值相同。[Ortok 单读者](../experiments/ortok/LinkStudy.md)中，目标变化时只检查 60 字节，等值修改及其撤销、重做均无需读取目标或写模型。数字限于实验接口，界面另验。
- [共同文档](../experiments/compare/Comparison.md)全部命中直接写出。[与 pulldown 的扩展对照](../experiments/compare/Pulldown.md)在 `f8164ef` 上定位了带尖括号的通用路径成本。050 拒绝单列。[Chrome 归档](../experiments/compare/ReferenceBrowser.md)最近一次为 `9729c09`，覆盖共同文档、编辑轨迹和删除线专项。最后的交叉闭合修复须另做实机重放。
- [首轮分段](../experiments/convert/research/dispatch/README.md)在 `f8164ef` 上完整记录 roots、split、replay 的差分、原始计时与换位结果。022、061 有重复收益，整组和 cross_inline_code 对布局敏感。保留实验，正式调度不变。[预筛消融](../experiments/convert/research/InlineWork.md)、[列表恢复](ListRestart.md)与[反引号摘要](TickAutomata.md)按各自适用条件复查。[后文信息](Lookahead.md)只对指定的输入族、访问契约和定稿期限给出界限。

## 收尾验证

`./experiments/check.ps1 -References -Ortok` 通过，覆盖 Rust 格式、Clippy、转换与引用、模型、双 Wasm 构建和流式检查。Node 通过 17 项，含内存增长与连续标记。另核对冻结输入和预期文件摘要，Wasm 字符串与字节入口对 68 篇成功样本逐字一致，050 两入口均返回地址错误。本机可在根目录运行 `./.tmp/round31/root/verify-final-frozen.ps1` 复查。此项使用 Node，实机浏览器另验。

[分段实验的离线命令](../experiments/convert/research/dispatch/README.md)已重算两版事件分组、配对计时和六窗回执。三个版本的历史库源码及两个计数探针均已从补丁还原并核对。归档的旧语义断言只随原基线运行。

## 接续顺序

- 先用 `cargo test --manifest-path experiments/convert/Cargo.toml --locked --release -j 1 --test styles` 核对当前样式基线。按首个原生块重分 `root/wide-scopes.log` 中的 2880 次差异。行首连续波浪线可开启围栏，日志样例涉及未闭合围栏尾部换行，逐项归因待做。分开消融连续串保护和作用域查找。保留链接、图片、代码、表格、额度与重放首错对照。
- 观察后续围栏中的 `<` 使长装饰进入队列的代价。先按语料岗说明核对 `.tmp/r31-fixed`、`.tmp/r31-wide` 和当前源码，再考虑整棵装饰子树安全直出的条件。表格触顶时行范围可倒置，不能依据祖先行裁剪单元格。先查 016、022、058、061、065–068 的入队和修复量，再测堆峰值。
- 按[同机复现](../experiments/compare/README.md)为当前提交建独立目录，核对冻结原文、HTML 与错误、Wasm 双入口和 Chrome 轨迹。旧 `.tmp/compare` 与 `root/tilde-*` 只作对照。按[配对说明](../experiments/convert/Paired.md)在新语义上重新核对独立重放。`.tmp/r31-securepass` 是从 `9729c09` 整理的待验草稿，生成器为 `root/renew.py`。须同步新基线，保持同一解析器、共享引用额度和完整检查点，分开测试 Destination 排空与 Expansion 立即停止。不同副本使用独立 `--target-dir`，避免同名 Cargo 产物串用。
- [宿主边界](../experiments/ortok/Boundaries.md)记录了感叹号紧邻普通链接被重读为图片的反例。`root/Ortok-escape-link-boundary.patch` 只在 `.tmp/r31-ortok` 的 `e0a10b9` 隔离副本核验。实际 Ortok 工作树保持原状。多读者、外部修订、系统剪贴板与输入到可见帧的延迟仍待验收。

## 本机交接

下列路径相对 `.tmp/round31/`。各岗已停止。草稿中的早期计划按上文版本边界取舍。冻结原文位于 `.tmp/round-next/recovered`，计数输入位于 `.tmp/r31-trace-f8164ef/cases`。异机按[文档恢复](../experiments/convert/Documents.md)重建。

- `root/` 保存主线程回执。`topology.rs`、`top-old.log`、`top-wide.log` 对应组合差分，`frame-cost.csv` 与 `fragment-*.csv` 对应分配及宿主读取。`final-accept.log` 记录 `./experiments/check.ps1 -References -Ortok`。本地临时目录不随 Git 分发。
- `corpus/HANDOFF.md` 汇总真实文档分组与待验的 `style/style_delta.py`。
- `cross/HANDOFF.md` 汇总跨解析器输入、版本与轮换复核，`Fresh.md` 说明重建步骤。
- `kernel/HANDOFF.md` 汇总首轮、重放、COFF 固定栈分配与布局审查，固定调用链的分配量只作局部证据。
- `restart/HANDOFF.md` 汇总连续标记、表格触顶、重启首错和编辑对照。
- `ortok/HANDOFF.md` 汇总宿主确认、选区历史、Wasm 验收与桌面边界。
- `theory/HANDOFF.md` 汇总理论岗证明、反例和有限穷举，`StyleClosure.md` 留有局部直出的待验条件。
