# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

[标记对照](../experiments/stream/Delimiters.md)复现连续星号使固定等待长度失效。[独立配对试验](../experiments/emphasis/README.md)验证嵌套星号与稳定边界，暂用分类索引，预览仍沿用先前的双星号试验规则。

[中日韩分类表](../experiments/stream/Cjk.md)通过 JS 语义对照，构建时生成。下一步在原生与 Wasm 配对试验中对照同一分类表，测量紧凑栈布局、峰值内存及集中闭合的事件传输。后续验证后置定义、取消及断流，区分解析、排队、绘制和 [Ortok 写入](../experiments/ortok/README.md)的成本。
