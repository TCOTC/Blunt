# 冻结文档覆盖

[文档核验](document_audit.py)重放整个[冻结清单](../convert/research/documents.tsv)，查看字节相同的真实文档能覆盖哪些输入。仅凭预选的[共同样本](real.py)会高估一致性。核验表不收录原文或 HTML，独立于计时流程。

## 复现

仅查看[首轮覆盖表](results/coverage/coverage.csv)及其交集可按[离线步骤](README.md)复算。重放全文时，先按[构建说明](README.md)使用 `-Documents` 准备适配器和预选样本的来源。完整清单还需要下列参考仓库。按[冻结清单](../convert/research/documents.tsv)的 `revision` 在本地取得对应提交，目录放在 `.tmp/` 下，名称与清单路径一致。

- [commonmark-spec](https://github.com/commonmark/commonmark-spec)、[lezer-markdown](https://code.haverbeke.berlin/lezer/markdown)、[markdown-cjk-friendly](https://github.com/tats-u/markdown-cjk-friendly)、[pleasant](https://github.com/friendlymatthew/pleasant)
- [thetarnav-streaming-markdown](https://github.com/thetarnav/streaming-markdown)、[vercel-streamdown](https://github.com/vercel/streamdown)、[wooorm-markdown-rs](https://github.com/wooorm/markdown-rs)

Go 模块原文来自 [Lute 适配器](lute/go.mod)锁定的模块缓存。可用 `python -B experiments/compare/recover.py .tmp/recovered-documents --gomodcache (go env GOMODCACHE)` 按原始字节摘要检查并导出，其他本地路径见[恢复说明](../convert/Documents.md)。在仓库根目录执行以下命令，输出使用尚未创建的目录。转换前后检查原文摘要，运行前后核对构建。重放期间保持二者不变。

```powershell
$lab = 'experiments/compare'
python -B "$lab/test_document_audit.py"
python -B "$lab/document_audit.py" .tmp/compare/coverage --inputs .tmp/recovered-documents/inputs --core 10
```

`summary.json` 记录输入与历史字段摘要、构建信息、失败清单和 `coverage.csv` 摘要。使用结果前检查成功退出、`build_verified`、`failed_documents` 和覆盖表摘要。原文缺失、摘要变化或适配器故障均保留分母。`prior` 区分原共同样本、原边界样本和新增样本。`origin` 标出来源，Go 依赖按模块分组。清单偏向开发文档和开源项目说明，同项目可能共用模板。

## 输出判读

- `h1` 指历史 Blunt 首轮生成的 HTML 摘要。各引擎的 `h1_match` 独立计算。当前 Blunt 重现该摘要后，才将其 HTML 用作逐字节参照。历史一致性只衡量旧行为的复现。基线变化或故障时，其他成功输出标记为 `no_reference`。
- `exact` 表示逐字节相同。其余输出由[受限签名](semantics.py)区分 `equivalent`、`different` 和 `unclassified`。签名忽略部分布局空白并解码部分实体。`unsupported` 说明超出范围的一侧，`kind` 和 `token` 定位首个不同的签名项。签名相同不足以断言浏览器渲染相同或符合规范。
- `line` 按 LF 从一开始计数，`first_byte` 从零开始。去掉互不重叠的共同前缀和后缀后，两侧各截到首个 LF 之后或剩余范围末端，得到半开区间的 `reference_end` 和 `actual_end`。边界可能位于 UTF-8 字符内部。转义和空白造成的首个字节差异可以早于签名差异。
- 原始清单内 `Stream::map` 作为目标时，预期 Blunt 返回 `Destination`。其他引擎返回 HTML 记为 `accepted`，返回相同错误码记为 `rejected`。此类样本按策略差异单列。

## 冻结结果与选择偏差

[首轮核验](results/coverage/summary.json)完成了清单中所有文档与引擎的组合。[逐项记录](results/coverage/coverage.csv)中，Blunt 重现 68 篇历史 HTML，并在 `050` 返回预期的地址错误。其余引擎在该项均生成了 HTML。在成功生成历史 HTML 的集合内，pulldown-cmark、MD4C、marked 分别有 51、10、8 篇逐字节一致，其余对照各有 20 篇一致。这个分布取决于当前方言、选项、序列化方式和 Blunt 的历史输出。

所有引擎的交集为 `001–006`、`033` 和 `062`，其中前一组来自 Blunt 自身。原先预选的共同文档只占交集的一部分。全交集更偏向项目文档，逐对交集又各有不同构成。比较速度时先固定交集和对手，报告各篇结果。

抽查 MD4C 与 Blunt 时，`012` 和 `034` 的差异能由字符引用写法解释，`009` 还涉及换行。`014` 和 `032` 的表头对齐分别用 `align` 属性或 `style` 声明，外部样式可能改变其表现。`043` 和 `049` 的标签和属性相同，文本边缘 LF 有别。`058` 的标签序列本身已不同。`018` 的注释和 `065` 的属性超出签名支持范围。这些输出继续留在差异记录中。

[逐对选择](paired_docs.py)会重新检查清单、覆盖表和历史输出摘要。`--peer all` 取全交集，改用单个引擎名可取对应交集。`--prepare` 重新生成每篇 HTML 并核对字节，`--review` 复查采样归属与逐轮耗时。本机保留 `inputs` 时加 `--verify-files`，逐篇重读原文与 HTML，按冻结记录核对长度和摘要。仅保留采样记录的历史归档可省略此选项。以下命令使用同一个尚未建过的实验目录，负载中断后只需续跑采样。

```powershell
$lab = 'experiments/compare'
$audit = "$lab/results/coverage"
$run = '.tmp/compare/shared'
python -B "$lab/paired_docs.py" $audit --peer all --inputs .tmp/recovered-documents/inputs --core 10 --prepare $run
python -B "$lab/bench.py" --folder $run --core 10 --wait 90
python -B "$lab/report.py" --folder $run
python -B "$lab/paired_docs.py" $audit --peer all --review $run --verify-files
```
