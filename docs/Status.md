# 当前进度

先读[本轮交接](Handoff.md)，核对工作树、提交和主机负载。以 [Rust 双向转换](../experiments/convert/README.md)为主，先核对输出与首错，再串行构建和计时。跨端验证按[复现入口](../README.md)准备依赖。

- 新基线已修复[删除线、交叉闭合与连续标记](../experiments/convert/Styles.md)。优先核对未闭合围栏末尾换行、样式入队范围与峰值，再重放[浏览器](../experiments/compare/ReferenceBrowser.md)和[同机对照](../experiments/compare/Pulldown.md)。
- [首轮分段](../experiments/convert/research/dispatch/README.md)已归档旧版原始数据和反例。先复核重放、首错与表格边界，再决定是否采用。[后文信息下界](Lookahead.md)区分读入原文和取得已决事件。
- [编辑片段借用](../experiments/convert/Edits.md)与 [Ortok 链接回写](../experiments/ortok/LinkStudy.md)已核对单读者修订。后续分别验收多读者、[流式定稿](Streaming.md)和[实际呈现](Ortok.md)。
