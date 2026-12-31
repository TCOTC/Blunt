# Chrome 全文输出核验

[本轮构建](results/references/source.json)在 Windows 的 Chrome 159 前台运行。[共同文档](results/references/browser/verify.json)按[命令行核验表](results/references/documents/checks.csv)预选，`001–006、033、062` 的四个入口全部逐字节一致。该组只能验证相同输入跨环境的输出。另取[手写轨迹](browser/traces/traces.mjs)，每步把当前全文视作已结束的文档。两类记录均为 `mode=all`，`batches` 为空，`timing_valid=null`。可据此核验全文转换，浏览器速度、增量更新范围和输入到显示的延迟须另测。

## 修复后复测

采用 [f8164ef 的 Wasm](results/pulldown/source.json) 和 `6654d5a` 的[桥接脚本](browser/bridge.mjs)，在独立页面逐组先验收输出生命周期和地址，再跑[共同文档](results/pulldown/browser/verify.json)、[间隔 64](results/pulldown/trace64/verify.json)及[间隔 256](results/pulldown/trace256/verify.json)。共同文档仍按上面的八篇核对，原生 [pulldown 专项](Pulldown.md)另有清单。两版对应报告的 `samples` 完全一致。桥接脚本在本机分别以 LF 和 CRLF 交付，摘要取自页面实际加载的字节。

[9729c09 构建](results/styles/source.json)另核对了[共同文档](results/styles/browser/verify.json)、[间隔 64](results/styles/trace64/verify.json)及[间隔 256](results/styles/trace256/verify.json)。三次构建的共同样本记录完全一致。针对[删除线修复](../convert/Styles.md)单独采集[手写输入和预期](results/styles/tilde/cases.json)。[实机结果](results/styles/tilde/verify.json)中 Blunt 两入口各八例均匹配，markdown-it 仅 `entity` 匹配，marked 的 `reverse` 和 `entity` 匹配。其余均为字节分歧。样本采用 Blunt 对显式代码、单波浪号和交叉作用域的处理约定，不能据此判定其他解析器有误。

在仓库根目录执行 `python -B experiments/compare/browser/review.py`，以 Python 标准库和 Node.js 同时复核各版[收据与样本](browser/review.py)。归档可查实际长度、首差和结果状态，完整的对手 HTML 需重跑。

## 逐帧差异

在[间隔 64](results/references/trace64/verify.json)和[间隔 256](results/references/trace256/verify.json)的报告中，每组各有 43 帧。Blunt 的字符串与字节入口各 43 帧一致，markdown-it 37 帧，marked 29 帧。共同一致 29 帧，余下 14 帧的名称和首差位置跨距离相同。帧包含回撤与重复终稿，两组共享操作序列。不能据此估算自然文档的出错率。

[页面](browser/study.mjs)先检查 [Wasm 输出持有和预期报错](browser/bridge.mjs)，再逐帧核对输入、预期摘要及实际输出。报告中的 `completed=false` 表示存在未通过的帧。两组均可按[逐帧复核程序](browser/trace_audit.py)读完，全部分歧为 `different`，转换异常 `error` 为零。下表按单组统计，偏移从零起，字节按预期到实际列出。

|轨迹与分歧帧数|引擎|首差与对照帧|解释范围|
|---|---|---|---|
|`shadowed-definition`，6|marked|`initial` 等在 73 处由空格变为 `>`，少 2 字节。`lose-backup` 一致。|图片属性和此前的链接均已匹配。marked 的 `image` 写出 `>`，预期为 ` />`。差异支持闭合格式解释，不能据此判定 `Straße` 的引用匹配有误。|
|`wide-list-tail`，2|marked|`next-item` 与 `undo-remove-blank` 在 20 处由 LF 变为 `<`，分别随距离少 66、258 字节。`remove-blank` 一致。|marked 的 `listitem` 直接在 `<li>` 后接内容。长度差恰为松列表项数，每项少一个换行即可解释。|
|`masked-reference`，3|两者|`initial` 与撤销在 34 处、`real-becomes-alias` 在 19 处由反引号变为 `<`，均少 6 字节。|有链接时 `/real` 已匹配，移去该定义后仍在代码内分歧。Blunt 只配对[同父反引号](../convert/Ticks.md)，[原始键测试](../convert/tests/projected_refs.rs)要求中间反引号留在代码中。首差与对手提前结束代码跨度相符。|
|`break-context`，3|两者|`complete` 与 `undo-inside-fence` 在 1 处、`close-before-break` 在 28 处由 `p` 变为 `b`。`inside-fence` 一致。|Blunt 将独占一行的 `<br>` 作为[段内换行](../convert/tests/inline.rs)，继续解析后文强调。对手的首差与长度符合原始 HTML 块处理。|

可分别用 `![x](/a)`、`* a\n\n* b`、`` `<u>`</u>` ``、`<br>\r\n**后**` 隔离上述规则，换行按转义解释。这些缩例用于定位，实测对象为完整帧。[适配器](browser/study.mjs)启用 markdown-it 的原始 HTML 与 XHTML 输出和 marked 的同步 GFM 输出，直接将各自的 HTML 编为 UTF-8。前两类可从 [marked 的锁定版本](pnpm-lock.yaml)的渲染器解释，后两类涉及语法选择。报告只保留首差和长度，无法据此证明其余字节或 DOM 等价。跨引擎计时仍以逐字节一致为准。

## 复核

在含归档的 Blunt 检出根目录运行，以下命令使用 `8fedf26` 收录的结果与轨迹生成器。完整文档由 [check_all](browser/audit.py) 仅用 Python 标准库复核。轨迹复核另用 Node.js 运行 `emit.mjs --frames`，只读本地模块，可用 `node experiments/compare/browser/traces/emit.mjs 64 --frames` 按名称查原文和预期 HTML。在 PowerShell 原生程序错误即停模式下，分别执行两条逐帧命令。每条应先输出完整 CSV，再因已记录的分歧返回非零状态。若提前中断或出现 `error`，需单独追查。再次运行真实转换时按[复测说明](README.md)准备 `43b0117` 的源码、依赖与构建产物。

```powershell
$lab = 'experiments/compare'
$run = "$lab/results/references"
python -B -c "import sys; from pathlib import Path; sys.path.insert(0,sys.argv[1]); import audit; p=Path(sys.argv[2]); audit.check_all(audit.load(p/'browser/verify.json'),audit.corpus(p/'documents/checks.csv'),audit.load(p/'browser/build.json'))" "$lab/browser" $run
python -B "$lab/browser/trace_audit.py" "$run/trace64" --distance 64
python -B "$lab/browser/trace_audit.py" "$run/trace256" --distance 256
```
