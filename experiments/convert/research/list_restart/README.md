# 松列表失败后的局部恢复实验

[准备脚本](prepare.py) 在仓库根目录调用 [来源核对](../source_identity.py)，从固定提交 `43b011736e19c604a395a7c6b5eeaccd314d1c0b` 读取转换源码、Cargo 清单和锁、规范读取器与冻结清单。它在新的本机目录应用 [实验差异](list.patch)，装入 [恢复测试](restart.rs) 和 [反例与小域验证](proof.rs)。生成的 `identity.json` 按原始字节记录基线和实验树的逐文件 SHA-256。补丁涉及的转换实现另按 LF 与受测版本核对。该实验独立于当前转换库的构建。

## 复现

需要本地 Git 对象与锁定依赖的 Cargo 缓存。完整复核使用 [离线恢复的冻结语料](../../Documents.md) 和 [CommonMark 规范](https://github.com/commonmark/commonmark-spec/blob/9103e341a973013013bb1a80e13567007c5cef6f/spec.txt)。按本机路径调整输入目录，重新准备须另选输出目录。规范按读取器统一换行后核对，冻结原文逐篇按长度和摘要核对，均由同一实验目录读取。只跑常规单测时省略 `--corpus`、`--spec` 和最后一条命令。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$run = '.tmp/list-restart'
python -B experiments/convert/research/list_restart/prepare.py $run --corpus .tmp/recovered-documents --spec .tmp/commonmark-spec/spec.txt
$manifest = "$run/experiments/convert/Cargo.toml"
$target = "$run/target"
cargo test --manifest-path $manifest --target-dir $target --locked --offline --release --lib -j 1 -- --test-threads=1
cargo test --manifest-path $manifest --target-dir $target --locked --offline --release --lib -j 1 simple::tests:: -- --ignored --nocapture --test-threads=1
```

- 常规复核要求真实保留位置、完整 HTML、剩余额度和首错一致。测试另从失败行重建候选作为对照。原型在越过空行时保存原文与 HTML 的末端，失败后从这对位置反查左项。窄额度反例检验两者的适用范围。
- 额外复核比较 CommonMark 示例、冻结整篇和独立原文片段。整篇逐篇断言通过初筛的列表候选为空，片段另查实际撤回量。若整篇出现候选，应在渲染后核对新切点，并重算覆盖统计。原统计取外层检查点，只适用于本次已验证的整篇范围。
- 计数覆盖逻辑写入和撤回。额外首遍解析、分配、布局变化与耗时须独立测量。
