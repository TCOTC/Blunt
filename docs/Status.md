# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

[独立配对试验](../experiments/emphasis/README.md)使用分类索引和紧凑栈，原生与 Wasm 共享[中日韩分类表](../experiments/stream/Cjk.md)，嵌套事件与边界已对照。预览仍沿用双星号试验规则。复测见[入口](../README.md)。

[Ortok 混合格式定稿](../experiments/ortok/README.md)已用真实内存模型验证，密集格式下写入路径占主要成本。下一步隔离模型写入与行投影，比较直接提交及剪贴板路径，核查峰值内存。语法研究继续处理转义、代码跨度、后置定义及取消和断流。
