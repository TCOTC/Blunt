# 同父反引号配对

在已划定的行内范围内，能否先确定[语义标签](../convert/Nesting.md)、代码和字面反引号，供强调与链接复用？若出现跨元素配对、相邻元素改变局部结果或孤立长串按串长分配内存，就需调整方案。

## 候选

[扫描器](src/lib.rs)记录无属性的已知标签与反引号串的字节位置。[配对器](src/runs.rs)逆序查找同父、等宽的最近闭串。转义仅缩短开串。Jump 逐层扫描时跳过完整子元素，Rollback 逆序进入子元素时记录索引变更，离开时恢复。短串使用固定数组，较长串按输入长度的平方根划分稠密表和稀疏表。

- TagsFirst 先固定标签，再配对代码。[朴素搜索](tests/oracle.rs)核对该策略的结果，两种布局另做逐事件对照。
- PreserveAnchors 在标签失配时尝试屏蔽代码中的标签，按关联区间检查原配对并尝试恢复失配端点，再按新边界复核。[边界测试](tests/boundaries.rs)覆盖伪标签、兄弟元素和转义。

## 歧义

PreserveAnchors 能将 ``<u>`<u>`</u>`` 中的内层起始标签识别为代码。外面再包一层同名标签，``<u><u>`<u>`</u></u>`` 的反引号会变成字面字符。将最初的片段与含伪结束标签的片段拼成 ``<u>`<u>`</u><u>`</u>`</u>`` 时，首尾反引号会配成一段代码。局部修复受相邻内容影响，保留为独立候选。

## 复测

在本目录执行以下命令。[样本](examples/bench.rs)从借入行内文本计至遍历事件并释放，块边界、链接、通用 HTML 词法、代码空白规范化及渲染另计。

```sh
cargo test --offline --locked
cargo run --offline --locked --release --example bench
cargo run --offline --locked --release --example bench --features measure-memory
```

本机为 Ryzen 7 7840H，rustc 1.101.0，x86_64-pc-windows-msvc。[计时](timing.csv)按样本、输入字节数、布局和策略分组，预热后轮换顺序，`ns_` 后缀为轮次，各列总纳秒除以 repeats 得单次均值。[分配](memory.csv)单独记录单次分配次数、累计字节与峰值堆字节。

- TagsFirst 的最大 `deep_tail` 样本中，Jump 与 Rollback 的峰值分别为 576 和 704 KiB。各档 `isolated` 峰值均为 48 字节。后续优先验证 Jump。
- 同策略 `mixed` 的 Jump 和 Rollback 各轮单次均值分别为 99～199 和 100～199 微秒。测量时有并行编译，耗时范围重叠。`fake` 在不同策略下输出不同，只比较同策略的布局。
