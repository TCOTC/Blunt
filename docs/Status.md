# 当前进度

接续先看[本轮交接](Handoff.md)，核对新构建和跨解析器基线，再验证列表末项恢复草稿。当前以 [Rust 双向转换](../experiments/convert/README.md)和[同机对照](../experiments/compare/README.md)推进[自研内核](Kernel.md)。优先检查真实文档的首个回退位置、局部语法冲突的重扫成本和共享语义的边界。性能试验按负载串行，先核对输出和错误。仓库根目录用 `./experiments/check.ps1 -RustOnly -References` 复核原生路径，跨端和编辑器依赖见[复现入口](../README.md)。

- [直接写出](../experiments/convert/Paragraphs.md)支持受限引用块、围栏、同列松紧列表和文末显式引用，按[闭合边界](Reuse.md)复用已写前缀。用[试写计数](ReferenceWrites.md)核对撤回与补写。[列表组合摘要](RowSummary.md)仍在逐行认证的小域验证。[行内嵌套](../experiments/convert/Nesting.md)与[反向导入](../experiments/convert/Blocks.md)以[冻结文档](../experiments/convert/Documents.md)按原字节重放。
- [同进程配对](../experiments/convert/Paired.md)证实 `062` 局部收益，整组提速尚不确定。[跨解析器记录](../experiments/compare/Results.md)仍对应早期内核。复测时用相同原文、完整 HTML 和首错筛选。
- [流式策略](Streaming.md)沿用稳定前缀和按序淡入。[预览验收](../experiments/web/Preview.md)覆盖字素、回拖和取消。[行内屏蔽](../experiments/emphasis/Inline.md)与[引用修订](../experiments/web/Revisions.md)继续检查长段落与批次中断。
- [局部编辑](../experiments/convert/Edits.md)与 [Ortok](../experiments/ortok/README.md)在隔离模型验证。延续[独立配对](../experiments/emphasis/README.md)、[线性定稿](../experiments/emphasis/Compose.md)与[分片状态组合](../experiments/emphasis/Transitions.md)的对照，检查提交和实际显示延迟。
