# 行内屏蔽试验

在已确定的段落中组合星号、ASCII 标点转义和反引号代码跨度。假设只需保留最早未确定的反引号开串，其间的星号无需尝试配对。若后续事件触及已放行范围、切分改变结果、单个长串引发重复扫描或短样本与对照不同，则重新检查假设。链接、块边界和换行转义另测。

[cmark](https://github.com/commonmark/cmark/blob/67e04302ad37a169f76fc2460ad54ccf6577f85f/src/inlines.c)记录查找中遇到的各长度位置并限制开串长度。[markdown-it](https://github.com/markdown-it/markdown-it/blob/afc279eb12917c9dc336cd366ab369d4ee955913/src/rules_inline/backticks.ts)首次遇到反引号时构建各长度末次位置索引。流式试验按接收顺序保存失配串的末次位置，仅在段落结束仍未闭合时使用。

[实现](src/inline.rs)保留源文与未结束串的长度。代码内只搜索等长反引号，闭串须等右邻字符或段尾确认。失配时从首个未配对串之后重读一次，按末次位置跳过后方无法配对的开串。索引按不同长度增长，累计扫描量为线性，哈希表按期望常数时间计。段尾仍可能集中处理整段。

[测试](tests/inline.rs)比较分片、稳定边界及全文。按根目录入口运行带 `-References` 的复测。Flanking 组与 markdown-it 的 HTML 一致。与 cmark 的分歧均涉及代码内容，分歧样本的代码内容与 markdown-rs 一致，部分代码外强调不同。测试中的 HTML 渲染仅用于对照。

例如输入 ``` x `` `a` `b` y ```，cmark 只识别 a。首次查找双反引号到达末尾后，成功配对 a 时覆写单反引号的末次位置，导致 b 被跳过。试验在重读期间保持索引不变。

用 `cargo run --release --locked --example inline` 分测追加与结束，比较普通段落、混合格式、外层失配和长度递增串。若字节扫描使常见输入持续退化或改变事件与放行位置则放弃。
