# 强调标记的确认时机

考察裸文本中单处加粗。若当前前缀解析出的目标加粗在追加后消失，该前缀就不能直接发布。对照首次收到闭合双星号、再读一个码点、读完连续星号和右邻码点。另比较中日韩标点放宽对配对的影响。

[输入生成](delimiters.mjs)组合前文、标点、连续星号、右邻字符及后缀。[结果](delimiters.txt)中 final_strong 为最终包含目标加粗的样本数，lost 各列为按上述时机提前发布会失效的样本数。组合枚举只用于找反例，比例不代表真实文档。末尾数组依次记录源文及各解析器的 HTML。

- [cmark](https://github.com/commonmark/cmark/blob/67e04302ad37a169f76fc2460ad54ccf6577f85f/src/inlines.c) 与 [markdown-it](https://github.com/markdown-it/markdown-it/blob/afc279eb12917c9dc336cd366ab369d4ee955913/src/rules_inline/balance_pairs.ts) 均按标记方向与长度余数记录回查下界，后者另有跳跃索引。处理 `**文` 后的连续星号时，若长度为 3k+1 且 k 为正，后接汉字和后接空格的配对结果不同。固定多等一个字符仍可能提前发布。
- [中日韩插件](https://github.com/tats-u/markdown-cjk-friendly/blob/56e57671f4d27884000b327335835845debbc60a/packages/markdown-it-cjk-friendly/src/index.ts) 放宽相邻字符对星号方向的限制，仍使用原配对算法。它允许 `**文，**字`，也会受连续星号影响。
- 等到星号串结束再读右邻码点，在本组输入内未观察到目标加粗消失。嵌套时还要看更早的开放标记，块结构与链接另测。

## 复现

复用[跨端实验](../web/README.md)的 Wasm 构建和[追加实验](README.md)的依赖。在 Blunt 根目录将 cmark 上述提交放入 `.tmp/cmark`。Windows 使用 MinGW，构建工具可放在 `.tmp`。测试将段落用分隔线隔开批量送入 cmark，其他实现逐例求值。

```powershell
cmake -S .tmp/cmark -B .tmp/cmark-build -G "MinGW Makefiles" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF
cmake --build .tmp/cmark-build --target cmark_exe
node experiments/stream/delimiters.mjs --verify
```
