# 追加与编辑的逐帧核对

在仓库根目录用 `experiments/compare/build.ps1 -Browser` 构建同一工作树的发布版。使用构建环境中的 Node.js 和 Python 执行下列命令。

```powershell
node --test experiments/compare/browser/traces/replay.test.mjs
node experiments/compare/browser/traces/emit.mjs --verify
```

[重放测试](replay.test.mjs)检查编辑坐标的整数边界、分片和 Unicode 合法性。`--verify` 把每一帧的完整 Markdown 和手写预期 HTML 存入 `.tmp/compare/` 下的独立目录，并打印路径。[原生核验](../../frames.py)逐帧启动 `blunt-compare.exe`，只读取启动响应并发送退出指令。再由 [Wasm 核验](../verify.mjs)逐帧调用字符串和字节入口。各入口读取同一组文件，以原始 UTF-8 字节比较全文 HTML。差异位置从零开始，文件名包含轨迹和操作名。更改转换源码后应重新构建。

在模式参数前加正整数可指定隔开编辑位置与受影响内容的段落数。`--verify` 可追加一个新目录路径。`--pairs 新目录` 只导出文件对，`--wasm` 只核对 Wasm 轨迹。省略模式时，标准输出为包含操作、分片位置和预期的 JSON。

在 [`09418f3` 对应的构建](../../results/source.json)上，`emit.mjs --verify` 和 `emit.mjs 256 --verify` 分别以 64 和 256 段间隔重放。每次 29 帧，原生程序、Node 中的 Wasm 字符串和字节入口均与手写的全文 HTML 逐字节一致。另通过 Wasm 接口的错误与结果持有检查。这些结果只覆盖每帧全文转换。

复核旧版报告时，使用该次采集对应检出中的 `trace_audit.py` 和轨迹生成器。上述历史记录对应 `09418f3` 的轨迹。新增轨迹追加到原列表之后，整组核验仍要求每一帧均有记录。

## 自然定稿

另按[预览构建说明](../../../web/README.md)准备同一次检出的 Web Wasm。在仓库根目录运行 `node --test experiments/compare/browser/traces/finalization.test.mjs`。该检查只用 Node 与两套现成 Wasm 产物，独立于 `--verify` 和前台浏览器。

[定稿检查](finalization.test.mjs)在 `stream-definition` 每个步骤分别自然结束。首段用实际单处加粗预览，后段用[引用修订](../../../web/Revisions.md)。接收时暂存未闭合标记，引用先显示字面，`/do` 仅在此处结束时生效。继续接收则确认带标题的 `/doc`。最终对照分段结果、原始分片合并后 Blunt 全文转换的字节及手写预期。另核对预览正常结束而全文拒绝链接的输入。段落和定义边界由固定样本给定，动画另按[预览验收](../../../web/Preview.md)核对。

## 前台浏览器

上述 Wasm 核验使用 Node。要对照浏览器内其他引擎，另运行 `node experiments/compare/browser/serve.mjs --traces`，在前台点击核对全部。保存 `/build.json` 和页面核验报告 `verify.json` 到独立目录，运行 `python -B experiments/compare/browser/trace_audit.py 目录`。指定距离时在 `--traces` 后追加正整数，在复核时用 `--distance` 指定相同值。逐帧输出存在差异时保留整份表并返回非零状态。此入口只核对每一帧的完整输出。

## 判定范围

参考 Wagner 与 Graham 的 [Efficient and Flexible Incremental Parsing](https://harmonia.cs.berkeley.edu/papers/twagner-parsing.pdf)，把“内容相同”和“当前上下文仍允许复用”分开核对。在 Markdown 中，围栏、前文容器和后置定义都会改变原文相同的段落。先用替换、回撤、遮罩与恢复操作检验复用条件，再统计应更新的位置和实际改写量。

- 每帧把当前文本视为已结束的文档。预期由 `traces.mjs` 独立构造。逐步追加与回改到同一终稿的路径还须具有相同的最终原文和预期 HTML。
- 重放先检查 UTF-8 字节位置、UTF-16 代码单元位置、删除内容和插入后的光标位置。追加分片可以落在字符或 CRLF 内部，流式解码合并后必须还原本次插入。
- 未闭合标记、尚未写完的定义、同名定义替换与撤销、围栏变化及行内遮罩用于检查旧内容是否需要更新。等长目标替换仍会改变前文链接，修改未生效的定义则应保留原输出。
- `break-context` 从未写完的 `<br` 追加到完整换行和加粗正文，再在前面插入围栏，依次检查代码里的字面标签、围栏后的换行和两次撤销。
- `wide-list-tail` 用星号后三个空格及对齐续行。间隔参数控制中间同级项的数量。仅在末尾出现空行时原列表仍紧，追加同级项后整份列表都变松。删除空行再撤销，检查每一项的段落标签和列表前的正文。
- `ascii-reference-shadow` 用大小写不同的 ASCII 键交叉引用行内代码与普通文字。改动首条定义须让备用定义生效，撤销后恢复原链接。
- 转换器每帧接收完整文本。分片重组和光标计算由重放器完成，`preview` 是场景标记。此对照能给增量实现提供每步定稿的正确性基准。实际分片消费、预览时机、局部失效范围、输入法交互、选区与撤销栈仍需在相应实现中验证。
- 本命令只核对内容。增量加速、内存复用、浏览器渲染和 Ortok 可见延迟需要独立测量。
