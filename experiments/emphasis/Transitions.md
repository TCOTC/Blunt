# 分片状态组合

问题是局部编辑后能否复用未改动片段的词法统计。试验只数原文中未被反斜杠转义的星号与反引号。它们是候选位置，代码跨度内的实际解释由行内解析器处理。若不同分片、树形或编辑改变计数或出口状态，拒绝该实现。分开比较首次建树、随机替换片段、连续追加与只查询转义状态。若逆向检查更快或建树成本难以收回，保留直接扫描。

## 来源

[JSON Huang](https://chunkofcoal.com/posts/gpu-json/) 首篇发表于 2026-12-27。Matthew Kim 的 [gpujson](https://docs.rs/crate/gpujson/0.1.0) 已有前期实现。[Pleasant 示例](https://github.com/friendlymatthew/pleasant/tree/e07e66fe3913314fb97094d76ad7999d1161722d/examples/json)先求字符串状态，再求标记边界、嵌套深度与父节点，输出扁平索引并校验。作者的 [M5 Pro 数据](https://github.com/friendlymatthew/pleasant/blob/e07e66fe3913314fb97094d76ad7999d1161722d/examples/json/benchmark.md)区分 GPU 驻留、上传与回读。浅层跳过父节点搜索对密集浅层输入有效，深层对照变化小。比较时需区分索引、解码结果与传输成本。

- [Ladner 与 Fischer](https://homes.cs.washington.edu/~ladner/papers.html)的并行前缀工作可追溯到 1977 年。[Piponi](https://blog.sigfpe.com/2009/01/fast-incremental-regular-expression.html)将自动机转移组合用于可编辑树。[Xi](https://xi-editor.io/docs/rope_science_11.html)提供行状态缓存和失效传播的对照。
- Levien 的[字符串反转义](https://raphlinus.github.io/personal/2018/04/25/gpu-unescaping.html)用转移表求每个位置的入口状态。[GPU JSON](https://raphlinus.github.io/personal/2018/05/10/toward-gpu-json-parsing.html)与[栈组合](https://raphlinus.github.io/gpu/2021/05/13/stack-monoid-revisited.html)讨论嵌套关系。[simdjson](https://arxiv.org/abs/1902.08318)提供 CPU 结构索引对照。

## Blunt 试验

片段 A 后接 B 时，对每个入口先应用 A，再将出口交给 B，累加候选数。可改变括号顺序，保留文本顺序。[压缩布局](src/transitions.rs)只存普通入口的结果、整片是否全为反斜杠及另一入口的计数差。入口只会影响开头反斜杠串及其后的首个字节，差值限于正负一或零。例 `\*a` 的两种入口有相同出口和不同计数。仅凭出口一致复用当前片段事件会出错。

[原生测试](tests/transitions.rs)穷举短串和切分，核对替换后的每个前缀。[Wasm 对照](../stream/markers.mjs)按字节切分，覆盖中文、表情和换行。强调匹配、等长代码闭串、后置定义继续使用专门状态。

[Ortok 输入轨迹](../ortok/Typing.md)比较不同长度的插入、回删和选区替换，验证局部状态缓存。

在本目录执行 `cargo run --locked --release --example transitions`。[首测](transitions.csv)对应 `3575a3c`，[布局复测](layout.csv)轮换双入口表与压缩版，[缓存对照](compact.csv)增加平铺前缀数组。后者从修改处更新到前缀状态相同为止。时间单位纳秒，update、restart、flat 包含替换和查询，index、backward 仅查询，均除以 steps 得单次均值后取各轮中位数。storage 为树节点预留字节。

本机原生 256 KiB 混排样本按 64 字节切分，压缩后树从 256 降至 128 KiB。缓存对照中，树更新并查询约 0.19 微秒，平铺数组约 2.83 微秒，树初建约 208 微秒。片长增至 1 KiB 后树降至 8 KiB，两种更新时间接近。仅查询转义时普通混排逆查更快，连续反斜杠是反例。保留长段重复编辑候选，流式追加直接续接状态。固定片段替换尚未覆盖实际编辑树分裂、界面更新或 GPU 调度。
