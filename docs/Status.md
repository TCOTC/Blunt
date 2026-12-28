# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

[独立配对试验](../experiments/emphasis/README.md)使用分类索引和紧凑栈，原生与 Wasm 共享[中日韩分类表](../experiments/stream/Cjk.md)，嵌套事件与边界已对照。预览仍沿用双星号试验规则。复测见[入口](../README.md)。

[Ortok 正式路径复测](../experiments/ortok/README.md)覆盖了独立提交的空段落合并写入与段内粘贴优化。解析器接入仍在试验，输入法和界面延迟待测。

[行内屏蔽试验](../experiments/emphasis/Inline.md)已核对转义、晚到的反引号与强调。Wasm 按需读取与原生轨迹一致，字节中断续传与取消释放通过。外层失配会集中产生结束事件。

[后置定义](Streaming.md)可能改变更早的强调和外层链接，AI 模式的引用范围待定。下一步验证集中返回的显示成本及取消后保留内容的策略。
