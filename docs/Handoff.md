# 2026-12-29 研究交接

今晚停止研究，主线程和各岗的实验均已结束。正式成果在 Blunt 的 `main`，Ortok 保持 `e0a10b9`。下次先读[当前进度](Status.md)，核实两个工作树、提交和 CPU 负载，按需读取下列资料。`.tmp` 是本机实验现场，未入库。各岗记录只代表当时的局部检查，最终验收以本页和归档为准。

## 已完成

- `4eb661d` 给出[文末定义的摘要与首错条件](ReferenceReuse.md)，用[分配观察](../experiments/convert/ReferenceCosts.md)核对节点容量临界值和零扩容预测。受限语法的构造检查通过。
- `5266c27` 在首行后预判完整空行，同列列表需要时只重读首批旧行一次。`320e22e` 从转换入口隔离通用对照。`f255454` 直接补写受限显式引用，保留首定义、首错与输出余额，测试构建区分[有效长度和累计写入](ReferenceWrites.md)。`563bc7d` 归档[两次换序对照及负例](../experiments/convert/Paired.md)。两阶段分别与上一步比较，耗时比不可直接相乘。
- `062` 的列表阶段保留 4799 字节原文，耗时比为 0.396 和 0.399。最终引用版再省去余下 644 字节的通用解析，相对列表版为 0.650 和 0.699。实际追加 5686 字节，撤回 44 字节，交付 5642 字节。整组 `real_forward` 的分位区间跨一。`013` 多一次分配。临时额度不足、文尾伪定义、长列表末尾才失败及普通紧列表均须继续检查。`065` 的独行换行优化见[原始测量](../experiments/convert/Paired.md)。
- 最终转换库通过格式检查、全目标 Clippy、50 项非忽略库测试，另跑 CommonMark 652 例与冻结文档 69 篇的通用路径差分。完整直写命中 12 篇。`050` 保持地址拒绝。按 Git 提交重算列表和引用两个方向的源码、驱动和输入摘要均匹配。隔离测试树的额外差分见 `.tmp/round-next/root/joined7-check.log`，最终加入测试计数后的日志为 `l8-r*.log`。
- `8454869` 验证[自然定稿](../experiments/compare/browser/traces/README.md)和[Ortok 链接修改](../experiments/ortok/Boundaries.md)。Node 的 11 项测试与原生模型 6 项测试通过，间隔 64、256 均生成 43 帧。Node 定稿用已有 Wasm，新增轨迹已通过原生模型的定向校验。前一轮浏览器记录和旧程序不代表本次新内核。交付分配重复核对一致，计时因主机负载达到 82.9% 中止，不报告该轮速度。

## 明日顺序

- 从 Blunt 根目录按[接入验收](Ortok.md)串行复跑 `./experiments/check.ps1 -References -Ortok`。只有主线程运行构建、批测和计时。单作业、低优先级，复测时沿用原逻辑核，等待 CPU 空闲并保留负载筛选和被排除的样本。检查剩余磁盘空间后再决定是否跑离屏桌面副本。
- `.tmp/compare/docs-base-six` 已按现行驱动重采 `a4af507` 的共同文档基线，原程序另存 `.tmp/round-next/root/a4af507-compare.exe`。其中 `062` 的旧版 Blunt 对 MD4C 与 pulldown 耗时比分别为 1.344 与 1.193。按[同机对照](../experiments/compare/README.md)运行 `./experiments/compare/build.ps1 -Offline -Documents -Browser -Core 10`，使用新目录。先验收原生、Node 与 Wasm 的输出和错误，再按 `paired_docs.py --peer all` 的九引擎交集重测。`check.py --documents` 的预选组不含 `062`。本机命令见 `.tmp/round-next/cross-audit/references/Rerun.md`。先核对两组输入与收据，再看耗时、尾延迟与内存。旧基线与同进程配对不能证明新版跨解析器排名。
- 新构建再跑 `node --test experiments/compare/browser/traces/finalization.test.mjs`、默认及长间隔的 `emit.mjs --verify`，核对全部冻结文档的两种 Wasm 接口与预期拒绝。用新浏览器报告检查帧覆盖、所有权及负载。现有 [Ortok 边界](../experiments/ortok/Boundaries.md)仅涉及模型，真实显示仍须独立验收。
- 再消化 `.tmp/round-next/list-restart`。这是独立未编译草稿，勿覆盖主树。`list_star_miss` 的 18964 字节见证中，从倒数第二项恢复的假设只需送入 57 字节。需证明同级项、空行、引用额度、表格及写入器初态成立，先断言实际切点和保留的 27599 字节 HTML，再核对成功与首错、整组分配和常规路径回退。理论岗的更短恢复范围有额外前提。按验收结果决定采纳或淘汰。

## 本机各岗记录

以下相对 `.tmp/round-next/`。暂停前为五个 High 岗与一个 Persistent 理论岗，未启用临时额外名额。

- `cross-audit/references/HANDOFF.md` 记录跨引擎输入改写、采样来源与复核脚本。`upgrade_docs.py` 是独立待验稿。
- `import/doc062/HANDOFF.md` 记录列表与引用的换序审查。`html-evidence.md` 和 `html_evidence.py` 保存原始 HTML 差异，待完整重放。
- `import/real-refs/HANDOFF.md` 记录真实语料的首次拒绝和补写计数。`pruning.md` 区分确认前支出与有用工作。
- `baseline-fast/ref-budget/HANDOFF.md` 记录引用额度、列表局部恢复的反例和首版单测入口。
- `cross-extra/trace-review/handoff.md` 记录流式定稿。`offscreen.md` 按现有脚本整理离屏复核边界，`handoff.ps1` 与 `handoff.rs` 尚未运行。
- `theory/HANDOFF.md` 记录列表恢复的理论前提。`ListInvalidation.md` 按隔离版本推导，实施前须与当前源码重新对照。
