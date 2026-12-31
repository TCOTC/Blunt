# 浏览器转换对照

先按[复测说明](../README.md)使用 `-Browser` 构建并运行 `check.py --documents`。服务需要本次核验目录内的 `inputs/` 和 `checks.csv`。浏览器重新核对 UTF-8 摘要、输出长度和每个字节，显示结果用纯文本。旧归档只需按下方独立复核流程重算。

也可将 `BLUNT_COMPARE_RUN` 指向按[冻结文档覆盖](../Coverage.md)用 `paired_docs.py --peer all --prepare` 新建的目录。准备阶段在原文旁保存经历史摘要校验的 HTML，所有引擎核对完成后才发布清单。该集合按完整文档的共同输出选取，适合复核命令行与浏览器的同一批原文。

```powershell
$env:BLUNT_COMPARE_RUN = (Resolve-Path .tmp/compare/html).Path
node experiments/compare/browser/serve.mjs
```

在前台打开命令打印的本机地址。先核对 Wasm 接口与全部样本，再选择单个样本计时。服务只监听回环地址，启动时读取代码、Wasm 与样本，修改或重新构建后重启。可改为给服务传入一组或多组 `case.md expected.html` 路径对，适合复核[逐帧对照](traces/README.md)中的单独状态。

## 构建后核验

仓库根目录运行 `./experiments/check.ps1` 时，分别重建预览与全文 Wasm，再串行验收字节接口、[持有结果](hold.test.mjs)、[删除线与编辑](tilde.test.mjs)、[重放与定稿](traces/finalization.test.mjs)。仅原生检查 `-RustOnly` 跳过这部分。已有产物可在本目录运行 `node --test --test-concurrency=1 hold.test.mjs tilde.test.mjs traces/replay.test.mjs traces/finalization.test.mjs`。

持有测试保留两份独立的 HTML 字节，经历显式扩容、地址及 UTF-8 错误，再成功调用后逐字节复核。若运行时拒绝显式扩容，诊断会标明该路径待验。日志记录采样点的线性内存容量，动态峰值和实际驻留量需另测。Node 验收与[前台 Chrome 记录](../ReferenceBrowser.md)分别归档。

## 输入与输出

- 三方计时从预解码的 JavaScript 字符串开始。Blunt 经过 wasm-bindgen 传入 UTF-8，Rust 返回独立的字节数组。markdown-it 与 marked 将 HTML 字符串交给 `TextEncoder`。计入生成可持有的 UTF-8 结果所需的编码与跨界复制。
- Wasm 输入对照单独比较同一实例的字符串和已编码字节入口。后者包含跨界复制和 Rust 的 UTF-8 检查。保留首次结果，在后续调用及错误后检查原字节，避免视图指向可变的 Wasm 内存。
- [服务](serve.mjs)校验命令行清单中共同样本的成功状态、实际与预期摘要、长度和引擎覆盖。[页面](study.mjs)另行核验各入口的返回值。计时批次内累计长度，计时结束后检查末次输出。其他调用若发生等长变化，只有逐次比对才能发现。

## 解释范围

[原始报告](study.mjs)包含样本、构建和清单摘要、浏览器标识、页面可见性、焦点、预热次数与轮换顺序。批次总耗时除以实际调用次数才是批次平均延迟。进入后台会中断，失焦、零时长或核验失败的结果只供排查。计时报告需要 `completed` 和 `timing_valid` 同时成立，系统负载需在宿主另行记录。

这里使用浏览器构建及其即时编译环境。加载、首次实例化、DOM 插入、布局、绘制和选区恢复另行测量。命令行与浏览器可以核对相同文档和结果，耗时按运行时分别解释。预热较短，重复使用同一字符串，适合诊断输入与输出开销。

## 独立复核

在仓库根目录运行以下命令。页面报告保留 UTC 时间、可见性、焦点、摘要与每个批次。[复核程序](audit.py)重建样本清单、轮换次序、调用上限和总输出字节，并核实 CPU 记录覆盖整段采样。机器忙碌比例在前一窗口至多为 42%，重叠窗口算术平均至多为 45%，每个窗口至多为 55%。短批次可能只与一个窗口重叠，整机平均无法识别浏览器线程单独受到的抢占。

```powershell
$lab = 'experiments/compare'
$run = "$lab/results/browser"
$samples = Get-ChildItem "$run/samples/*.json" | Sort-Object Name | ForEach-Object { $_.FullName }
python -B -m unittest discover -s "$lab/browser"
python -B "$lab/browser/audit.py" --checks "$lab/results/html/checks.csv" --build "$run/build.json" --verification "$run/verify.json" @samples
```

重新采样时在另一终端运行 `python -B experiments/compare/browser/meter.py .tmp/browser-cpu.csv --seconds 180`。计量器使用新文件。等到记录覆盖一个完整的前置窗口，再在前台操作页面。保存服务的 `/build.json`、完整核验的 `verify.json` 及每次计时的 JSON。将上述命令的核验表和文件路径指向本次运行，另加 `--strict --meter .tmp/browser-cpu.csv --save-dir .tmp/browser-samples`。严格模式要求同页先完成全部核验，刷新后需重新核验。保留原始 CPU 记录，失败报告与原因单独留存。旧档按原规则复算，[排除记录](../results/browser/excluded)预期因超出负载门槛而失败。
