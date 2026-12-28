# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

下一步测量边界查询和等待量，验证拆分围栏事件能否提前释放代码内容。继续研究跨行、不等长配对与后置定义，区分解析、排队、绘制和 [Ortok 写入](../experiments/ortok/README.md)的成本。
