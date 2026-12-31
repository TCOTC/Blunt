# Blunt 与 pulldown 的完整转换

[本轮构建](results/pulldown/source.json)在 [Windows 11 逻辑核 10](results/pulldown/build.json) 上比较全文 Markdown 到 UTF-8 HTML。51 篇逐字节一致的文档中，Blunt 的两轮耗时范围在 13 篇上整体低于 pulldown，在 27 篇上整体更高。按逐篇批均耗时比的中位数，完整直写为 0.270，通用路径中未经过尖括号处理的为 1.272，经过的为 1.893。两轮足以定位复测对象，速度归因还需独立消融。此前[九引擎共同文档](Comparison.md)全部属于 Blunt 可直接写出的子集，不能代表通用路径。

## 来源与分母

[历史覆盖表](results/coverage/coverage.csv)中 68 篇成功生成 HTML。[重放计划](results/pulldown/replay.json)和[本轮核验](results/pulldown/checks.csv)取两引擎共同匹配历史 HTML 的 51 篇，占原文 221902/447190 字节。至少 10000 字节的 14 篇只入选 `011、068、069`，合计 55472/258724 字节。余下 11 篇中，八篇共用多语模板，三篇有居中页首。地址拒绝 `050` 单列。

每次尝试用独立进程，第二轮反转文档和引擎顺序。[原始记录](results/pulldown/samples.jsonl)含 204 次有效尝试和 38 次排除。每轮先把每批耗时除以调用数，再取中位数。[逐篇比值](results/pulldown/contrast.csv)为 Blunt 两轮中位数除以 pulldown 两轮中位数。只有两侧轮值范围分离才计为更快或更慢。交叠列仅含同轮方向一致的文档，反转列表示换序后方向改变。

|[来源](../convert/research/documents.tsv)|篇数|原文字节|Blunt 更快|Blunt 更慢|交叠|反转|
|---|---:|---:|---:|---:|---:|---:|
|Blunt|12|49534|7|5|0|0|
|markdown-it|16|51115|1|7|7|1|
|vercel-streamdown|10|51747|1|7|2|0|
|其余来源|13|69506|4|8|1|0|
|合计|51|221902|13|27|10|1|

按[路径分组](results/pulldown/grouping.json)，完整直写的 12 篇全部更快。进入通用解析且未做尖括号预处理的 19 篇中，只有 `012` 更快，原文 700 字节只将 182 字节后缀交给主解析器。`045` 两轮比分别为 0.760、1.340，合并比 1.017 掩盖了反转。进入尖括号预处理的 20 篇均在两轮中较慢，其中 18 篇范围分离。

## 优先复测的个案

|文档|原文 / HTML 字节|首轮比|次轮比|合并比|[批均中位耗时](results/pulldown/timing.csv)，微秒，Blunt / pulldown|
|---|---:|---:|---:|---:|---:|
|016 CommonMark 说明|7866 / 8299|2.128|2.088|2.108|46.97 / 22.28|
|022 CJK 实现指南|8324 / 11661|2.341|1.895|2.087|85.93 / 41.18|
|061 Streamdown 样式说明|4152 / 4723|2.755|2.366|2.548|40.53 / 15.90|
|068 goldmark 说明|25644 / 30963|1.320|1.616|1.446|377.75 / 261.20|

- 相对差最大的 `061、058、060、055` 均来自 Streamdown。`058` 的 Blunt 轮值相差约 111%。去掉该来源后 `016` 的比值最高，两侧的轮间变化均低于 1%。先用 `016` 复核稳定性。
- `061` 的首个左尖括号位于 TSX 围栏。`068` 的首个 `<br>` 在表格行内代码中，绝对耗时差最大，约 116.55 微秒。只看这两篇，逐篇比值等权平均约 2.00，两边各把每篇耗时相加再相除约 1.51。后者对应各处理一次的估计，不能当作拼接文档实测。
- `022` 第 24–26 行是引用定义，全部 `<` 只出现在第 84–85 行的 Mermaid 围栏。直写[预检](../convert/src/simple.rs)即退出，已有定义又使[通用路径](../convert/src/lib.rs)从头处理行内事件，未触发重放。两轮有效的单次调用中，Blunt 最短 76.9 微秒，pulldown 最长 63.0 微秒。Blunt 的一次 305 微秒调用所在尝试阶段负载达 81.25%，整次排除。另看无尖括号的 `013`，批均比 1.303，单次 P95 却为 35.300 对 46.695 微秒。

## 解释与复核

[两条入口](src/main.rs)共用同一 Rust 可执行文件。通用路径都启用表格和删除线，并使用 pulldown 的 HTML 写出器。Blunt 另检查地址、引用展开和输出预算，并处理原始 HTML。完整转换耗时无法拆出这些步骤各自的代价。首份输出核对长度与摘要，计时循环只检查累计长度。

[差异复核](results/pulldown/by_peer.json)重放其余 17 篇和 `050`。按限定规则转义原始块、注释、语言标签或改写 `<br>` 与 LF 后，15 篇全文一致。`049` 在签名中是 LF 对段落结束标签，`051` 是表格文字多一个前导 LF。`030、031` 首次变换的残余偏移为 10758、17720。[追加复核](results/pulldown/by_peer_div.json)仅将各篇六对独行 `div` 起止标签转为文字段落，保留内部内容，两篇也都全文一致。这些改写可能改变可见文字、元素结构或再导入结果。计时只用改写前即一致的文档。`050` 仍为 Blunt 返回 `Destination`，pulldown 输出 HTML。

在含归档的 Windows 检出根目录用 Python 3.11 及以上版本[离线重算](README.md)。核对原文、重放转换或重建计数轨迹另需相应输入与构建产物。

```powershell
$lab = 'experiments/compare'
$run = "$lab/results/pulldown"
python -B "$lab/paired_docs.py" "$lab/results/coverage" --peer pulldown --review $run
python -B "$lab/contrast.py" $run
python -B "$lab/grouping.py" --session $run --expect "$run/grouping.json"
```

分组复算核对归档的[源码和语料摘要](../convert/research/results/inline/receipt.json)、[计数表](../convert/research/results/inline/summary.json)、采样和覆盖表。另按[行内观察说明](../convert/research/InlineTrace.md)以 `f8164ef` 重建计数副本并生成汇总后，运行 `python -B experiments/compare/grouping.py --session experiments/compare/results/pulldown --trace .tmp/inline-trace`。此命令同时核对原始采样和轨迹源码。另有完整的本机采样输入时，改用本机采样目录并加 `--verify-files`，检查原文与交付 HTML。

[差异复核脚本](by_peer.py)要求同一构建的程序和驱动、原机环境和完整冻结原文。传入 `--session` 和 `--inputs` 指向本机采样目录和冻结原文目录。再次传入 `--follow-up` 指向首次 JSON 的原始文件即可单独检查独行 `div` 的解释。保留首轮分类，所有替换只用于诊断。
