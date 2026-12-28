# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

[独立配对试验](../experiments/emphasis/README.md)使用分类索引和紧凑栈，原生与 Wasm 共享[中日韩分类表](../experiments/stream/Cjk.md)，嵌套事件与边界已对照。预览仍沿用双星号试验规则。复测见[入口](../README.md)。

[Ortok 隔离试验](../experiments/ortok/lab/README.md)验证了空段落一次写入正文并合并连续样式，密集格式下耗时和净堆分配峰值均下降。候选接口留在 Blunt，正式接入前须验证非空目标、输入法和界面延迟。

下一步研究转义与代码跨度如何屏蔽强调标记，验证晚到的反引号对稳定前缀的影响。后续处理后置定义、取消和断流。
