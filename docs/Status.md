# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

围栏起止事件可提前放行代码。浏览器预览采用空事件返回空值。[强调对照](../experiments/stream/emphasis.mjs)复现中文标点、跨行、相邻标记的改判。下一步对照 cmark、markdown-it 和中文友好规则，评估语义差异、所需后文及等待代价。后续验证后置定义、取消及断流，区分解析、排队、绘制和 [Ortok 写入](../experiments/ortok/README.md)的成本。
