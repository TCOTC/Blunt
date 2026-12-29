# 规模样本的事件与分配

[初次计数](scale-operations.csv)采用以 `6baac73` 为基础的本机工作树，对照[规模模板](../compare/scaling.py)及等长变体。用[分配示例](examples/scale_operations.rs)分别记录初次观测和[整合后复测](scale-optimized.csv)。这些数据与[初次规模计时](../compare/results/scale/build.json)的源码版本和观测指标不同，不能逐行配对归因。

每个输入先分别核对 Blunt、直接 pulldown 和实验写出器的 HTML。`tree` 只构造和释放 pulldown 解析器，`events` 完整消费事件，`direct` 直接生成 HTML，`blunt` 调用[转换入口](src/lib.rs)。各阶段独立测量，累计分配含扩容，峰值描述测量区间内同时存活的堆字节。文本事件和写调用来自直接 pulldown。合并实验在事件生成后借用相邻且内容与源区间一致的文本，记录 `fmt::Write::write_str` 调用数。它仍须生成并检查事件，调用次数的降幅不能换算成加速比。

## 对照发现

- 错配分隔符。`mismatch` 重复 1024 次时产生 6146 个文本事件，合并后写调用从 6153 降至 9。仅保留星号和下划线时有 4098 个文本事件，仅保留左方括号时有 2050 个。合并发生前，原组构建解析树的累计分配已达 629280 字节。这个对照支持减少写调用，无法说明构建与遍历成本随之降低。
- 伪标签。最大档 `pseudo` 有 2048 个有效行内 HTML 事件，写调用由 16387 降至 12291。各档 `pseudo` 和只保留有效标签的 `valid` 中，Blunt 相对直接生成 HTML 均多分配两次，累计多 536 字节。只保留伪标签或将左尖括号全部换成普通字符时，分配次数相同，累计多 24 字节。差额与[配对队列](src/inline/buffer.rs)复用容量相符。该对照不能排除逐标签判断与转义耗时。
- 多反引号。`ticks` 的外层定宽 24，正文内一段宽 23。`two_inner` 将内段换成以字母隔开的两段宽 11 的反引号。最大档两者输入均为 75784 字节，输出均为 39951 字节，内容不同。写调用均为 4099 次，建树均分配 5 次。消费完整事件时分别分配 14 和 1039 次，Blunt 完整转换分别分配 15 和 1040 次，峰值同为 768048 字节。[pulldown-cmark 0.13.6](https://github.com/raphlinus/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/parse.rs#L1907-L1946) 略过首个异宽候选，第二个才建立队列，[闭合后清空](https://github.com/raphlinus/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/parse.rs#L575-L600)。在各档先扣除各自的建树分配次数，`two_inner` 相对 `ticks` 额外增加 `n+1` 次。原始计时模板只有一段异宽标记，不能用这个变体的额外分配解释原始耗时。
- 扩容边界。`ticks` 从 20 次增至 21 次时建树分配次数由 3 增至 4，同一区间内，无内段和两段内标记的对照分别保持 3 和 4 次。这与[初始容量](https://github.com/raphlinus/pulldown-cmark/blob/014b61d38d235f382935bb676bab872b7680afa2/pulldown-cmark/src/firstpass.rs#L28-L36)及节点数跨档相符，不能据此解释更大档位的时间波动。

## 同行多反引号

[直接写出](src/simple.rs)用开标记的宽度筛选同行闭合位置。遇到竖线、跨行、转义、元素或可能构成围栏的前缀时仍交给通用路径。最大档的 `ticks` 与 `two_inner` 都只分配一次，峰值降至 75792 字节，等于暂存输出的初始容量。两版的差异仅出现在 `ticks`、`no_inner` 和 `two_inner` 的 Blunt 分配字段中。分配减少本身不能证明耗时下降，短标记和失败回退须另用[配对试验](Paired.md)核对。

在本目录运行 `cargo test --release --locked --lib simple::tests` 核对[逐项对照](src/simple/tests.rs)，再运行 `cargo run --locked --release --example scale_operations`。各实现须先逐字节交付预期 HTML，程序再打印 CSV。分配与容量受依赖版本、构建方式和目标平台影响。
