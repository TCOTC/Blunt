# 跨解析器对照

问题是同一台机器处理同一份 UTF-8 Markdown，交付相同 HTML 的代价。以[完整转换](Engines.md)为主，另看纯解析、[输入规模](scaling.py)、[浏览器](browser/README.md)与[追加和编辑轨迹](browser/traces/README.md)。先查语义和错误，再看耗时、内存与负载。当前 Blunt 对受限的[常用块](../convert/Paragraphs.md)直接写出，其余语法借助 pulldown-cmark。实测数据与局限见[同机对照记录](Results.md)和[冻结文档覆盖](Coverage.md)。

## 复算历史记录

在仓库根目录用 Python 3.11 及以上版本分别运行命令行和浏览器测试。测试用标准库读取[历史归档](results)和[冻结清单](../convert/research/documents.tsv)，用系统临时目录检查异常记录。可单独运行下列两条命令。

```sh
python -B -m unittest discover -s experiments/compare
python -B -m unittest discover -s experiments/compare/browser
```

Windows 上可另用 PowerShell 7.4 及以上版本重建共同文档清单。命令行采集和报告脚本在导入时加载 Windows 主机计数接口。历史归档按原字节保留换行，避免重新保存。原始文档与 HTML 另行恢复后才能加 `--verify-files`。[逐帧核验](ReferenceBrowser.md)另需 Node.js。

```powershell
$lab = 'experiments/compare'
python -B "$lab/paired_docs.py" "$lab/results/coverage"
```

## 复测当前源码

使用含 `6baac73` 提交的 Git 检出和支持 `--no-lazy-fetch` 的 Git。构建需要 Rust、Go、Node.js、pnpm、MinGW 的 `cc.exe` 和 `mingw32-make.exe`，以及 PATH 中的 CMake 或仓库本地的 `.tmp/cmake-tools/cmake/data/bin/cmake.exe`。本地使用 pnpm 12.30.1 和 CMake 4.5。Wasm 还使用 `wasm32-unknown-unknown` 目标与 [Cargo.lock](browser/Cargo.lock) 对应的 wasm-bindgen CLI。依赖版本和编译选项见[引擎说明](Engines.md)与[构建脚本](build.ps1)。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$env:GOMAXPROCS = '1'
$core = [Environment]::ProcessorCount - 1
$lab = 'experiments/compare'
& "$lab/build.ps1" -Documents -Browser -Core $core
python -B "$lab/provenance.py" verify --local
python -B "$lab/smoke.py"
node "$lab/browser/traces/emit.mjs" --verify
$run = '.tmp/compare/html'
python -B "$lab/check.py" --documents --core $core --folder $run
Copy-Item -LiteralPath .tmp/compare/source.json -Destination $run
python -B "$lab/bench.py" --core $core --folder $run --wait 30
python -B "$lab/report.py" --folder $run
python -B "$lab/contrast.py" $run
python -B "$lab/provenance.py" verify "$run/source.json" --local --run $run
```

[构建凭据](provenance.py)记录 Rust 源码、依赖锁、工具链和产物摘要，启用 `-Browser` 时还关联 Wasm 与胶接脚本。`base_commit` 标识构建起点，源码摘要用于核对实际工作树。下次构建会覆盖 `.tmp/compare/source.json`，每次成功构建单独保留一份，重复 `--run` 可关联同一构建的其他采样目录。归档复核在匹配的源码检出中省略 `--local`。其他引擎的构建身份见各次 `build.json`。

比较两个完整 HTML 目录可用 `compare_builds.py 旧目录 新目录`。须保持用例、顺序和逻辑核相同。默认示例选择本机最后一个逻辑核，初始归档使用逻辑核 `10`。处理器型号与逻辑核相同仍需另行确认物理机和运行条件。

- 每次核验用新目录。构建时按固定提交取得参考源码，离线重放可加 `-Offline` 并沿用原依赖缓存。已有仓库的版本或跟踪文件不符时会停止。[真实文档](real.py)优先使用冻结输入，也可从本地提交按摘要恢复原始换行。完整语料恢复见[真实文档往返](../convert/Documents.md)。
- `check.py --documents --parse` 使用独立目录核对 HTML 与结构计数，计时和汇总命令沿用该目录。`check.py --scale` 也使用独立目录，核对各档与边界后按整族筛选。`contrast.py $run --growth` 按输入字节变化报告同族相邻档的时间倍率。
- `bench.py` 可重复执行。负载过高的记录保留并排除，重测从同一用例、同一引擎继续。`--wait` 给单次预检留出等待时间。`--limit` 限制新增采样次数。核对表、引擎构建、运行环境、核心或轮数改变后另建目录。以 `report.py` 成功输出 `timing.csv` 为完整运行的判据。`--partial` 只供排查进度。
- Windows 系统累计时间在预热或采样阶段停滞时，本次无法计算该阶段的忙碌比例。采集器显示 `deferred` 并保留原位置，待下次执行时重测。只有完整样本进入 `samples.jsonl`。计数倒退时报错。驱动文件也属于构建指纹，更新驱动后用新目录采样。
- 归档保留 `checks.csv`、`build.json` 和 `samples.jsonl`，`report.py` 可离线再生成汇总。`contrast.py` 按用例给出耗时比和顺序变化，分子是 `anchor`，小于一表示其用时较短。`stable_pair` 要求正反两轮的时间范围分离。`stable_fastest` 还要求两轮及合并后的最快对手相同且唯一。该判据只反映本次重复测量，不代表统计显著性。

## 测量口径

[采集器](bench.py)为每个用例的每个引擎单独启动进程，限制在指定逻辑处理器，以低于正常的优先级运行。首轮随用例轮换引擎起点，次轮反转用例和引擎顺序。进程先重新核对完整输出，再独立预热、校准批量、记录批次总时间和单次延迟。批量吞吐用每轮每次耗时中位数的中位数换算，按原文 MiB 计。单次 P50 与 P95 来自实际单次调用。`round_spread_pct` 是两轮中位耗时之比超过一的百分数。

[主机计数](machine.py)使用 [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes) 计算采样前、预热、测量及整体 CPU 忙碌比例，用 [GetProcessTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes) 与墙钟时间交叉检查进程获得的执行时间。采样时间包含驱动交互，批次耗时只取引擎内部计时。进程 CPU 计数粒度较粗，短区间比值可能略高于一。峰值工作集包含启动、运行时、输入、首轮核对和其他常驻数据，私有字节是测量结束时的进程值。内部堆分配另见[双向转换的配对试验](../convert/Paired.md)。

同一处理器上的抢占、共享缓存、频率、温度、启动时布局和即时编译仍可能影响测量。参考 [Mytkowicz 等对系统测量偏差的研究](https://www2.ccs.neu.edu/racket/Performance/mytkowicz.pdf)，保留每轮顺序、环境及原始样本。方向反转或区间重叠时先在不同负载窗口复测。合成输入按少量模板放大，真实文档只选共同输出子集，不能据此推算通用排名。
