# 追加输入的重复工作

## 观察

问题是复用语法树能否减少已输入正文的重复读取。若相同前缀的正文读取量与从头解析相同，该样本即为反例。

- [Lezer Markdown](https://code.haverbeke.berlin/lezer/markdown/src/commit/cf3779e7578855184944dcabb427b4142648ce38/src/markdown.ts) 的 `FragmentCursor` 向前查找空行，按块复用。短段落可跳过，单个长段落、软换行段落与未闭合围栏的正文读取量等于从头解析。围栏内加入空行能缩短回查，正文仍被重读。
- [streaming-markdown](https://github.com/thetarnav/streaming-markdown/blob/5c331f58870b9f823c9384b76b23c9ff7596a9a4/smd.js) 的 `parser_write` 续用状态。样本合并相邻文本后，整段、逐码点与各处切成两片的事件一致。内联链接发出目标地址。完整、折叠和简写引用的前置与后置定义样本中，目标地址事件数均为零。分片一致性和语法覆盖须分开验收。

## 源码对照

- [Streamdown](https://github.com/vercel/streamdown/blob/3cb4202e9ee92632a9b3e986fb8cfb0639403bd1/packages/streamdown/lib/parse-blocks.tsx) 的 `reuseParsedBlocks` 核对前缀并重新分解尾部。含链接定义时保留整篇以便引用解析。需分别计量前缀检查、分块和渲染。
- [markdown-rs](https://github.com/wooorm/markdown-rs/blob/1506572f9b406431402928f3a8b3df0b4ae2d8f5/src/parser.rs) 在进一步分词前收集定义，可作为[跨端实验](../web/README.md)的全文参照。

## 未闭合加粗

输入 `这里是**重点`，markdown-rs 全文渲染保留星号。[Streamdown](https://github.com/vercel/streamdown/blob/3cb4202e9ee92632a9b3e986fb8cfb0639403bd1/packages/streamdown/lib/streamdown.tsx) 的 Remend 临时补齐星号。streaming-markdown 先发出加粗的「重」，下一片或结束时补「点」。[Ant Design X](https://github.com/ant-design/x/blob/a68136307c78a5a41ede9c071cdc53bc6ff2fefb/packages/x-markdown/src/XMarkdown/hooks/useStreaming.ts) 提供暂存占位与临时补齐，结束后传递原文。前两种流式行为见测试，Ant Design X 依据源码。

## 复现

在本目录使用 Node.js 26.15.1、pnpm 12.30.1 执行 `pnpm install --frozen-lockfile --ignore-scripts` 和 `pnpm check`。用 `node check.ts` 输出新观测。依赖版本见锁文件。Lezer 与 streaming-markdown 的发布包源码已与所引提交核对。

完成[跨端实验](../web/README.md)的 Wasm 构建后，在本目录运行 `node emphasis.mjs` 复核[流式语义反例](../../docs/Streaming.md)。Lezer 标记范围使用 UTF-16 码元，追加事件使用 UTF-8 字节。

在本目录用 `pnpm check:pairs` 核对原生与 Wasm 配对、增量字节输入和[预览分片](../web/Preview.md)。运行 `pnpm check:references` 前另按[标记对照](Delimiters.md)准备 cmark，按[中日韩分类](Cjk.md)准备插件测试语料。

[原始记录](reads.csv)按样本、UTF-16 长度和追加步长组织。每次追加后比较 Lezer 全量与复用树的节点类型、嵌套和位置。fresh 与 reuse 分别累计按行接口 chunk 和范围接口 read 返回的 UTF-16 单位数。统计包含重复请求，不能据此推算 CPU 时间或实际复制量。样本使用 ASCII，具体生成方式见 [check.ts](check.ts)。
