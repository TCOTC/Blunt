# 当前进度

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

[独立配对试验](../experiments/emphasis/README.md)使用分类索引和紧凑栈，原生与 Wasm 共享[中日韩分类表](../experiments/stream/Cjk.md)。[线性定稿](../experiments/emphasis/Compose.md)已在隔离模型复测，深嵌套受益，普通混排仍主要耗在模型写入。预览仍沿用双星号试验规则。

[Ortok 正式路径复测](../experiments/ortok/README.md)覆盖了独立提交的空段落合并写入与段内粘贴优化。解析器接入仍在试验，输入法和界面延迟待测。

[行内屏蔽试验](../experiments/emphasis/Inline.md)已核对转义、晚到的反引号与强调。Wasm 按需读取与原生轨迹一致，字节中断续传与取消释放通过。外层失配会集中产生结束事件。

[引用修订](../experiments/web/Revisions.md)用 Rust 与 Wasm 验证按段合并，密集命中时全文重算更快。[分片状态组合](../experiments/emphasis/Transitions.md)已核对转义和计数，优先研究长段反复编辑。下一步在真实编辑轨迹复测，并验证集中修订的显示成本与取消策略。
