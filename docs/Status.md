# 当前进度

当前主线是 [Rust 双向转换](../experiments/convert/README.md)。已确认[行内嵌套规则](../experiments/convert/Nesting.md)。原型保留标签内部排版，隔离跨标签反引号和链接，部分冲突可复用前文。下一步独立验证链接、图片与后置引用，研究配对前确定边界、事件缓存成本和反向转换保真。用 `./experiments/check.ps1 -RustOnly -References` 复测。

## 相关研究

[预览策略](Streaming.md)已确认。[追加原型](../experiments/append/README.md)提供稳定前缀，[浏览器预览](../experiments/web/README.md)已接入 Wasm 事件。Chrome 逐位置核对短语、长句、未闭合及孤立星号通过。长句等待配对时仍会停顿。

[独立配对试验](../experiments/emphasis/README.md)使用分类索引和紧凑栈，原生与 Wasm 共享[中日韩分类表](../experiments/stream/Cjk.md)。[线性定稿](../experiments/emphasis/Compose.md)已在隔离模型复测，深嵌套受益，普通混排仍主要耗在模型写入。预览仍沿用双星号试验规则。

[Ortok 正式路径复测](../experiments/ortok/README.md)覆盖了独立提交的空段落合并写入与段内粘贴优化。解析器接入仍在试验，输入法和界面延迟待测。

[行内屏蔽试验](../experiments/emphasis/Inline.md)已核对转义、晚到的反引号与强调。Wasm 按需读取与原生轨迹一致，字节中断续传与取消释放通过。外层失配会集中产生结束事件。

[分片状态组合](../experiments/emphasis/Transitions.md)已在 [Ortok 输入轨迹](../experiments/ortok/Typing.md)复测，局部查询优先保留固定内存方案。跨位置改写与稀疏格式提交的尾延迟待查。

[引用修订](../experiments/web/Revisions.md)已在 Chrome 对照视口优先、离屏调度、阅读位置补偿与取消。超长段落的修订延迟与分批中断待测。
