# 中日韩标记分类试验

目标是保持[插件](https://github.com/tats-u/markdown-cjk-friendly/tree/56e57671f4d27884000b327335835845debbc60a/packages/markdown-it-cjk-friendly)对星号与下划线的判断，减少重复的 Unicode 分类。先核对左右方向、标记长度及完整 HTML。任一差异均需复查。扫描收益须经整篇渲染复测。

## 结果

- [语义](cjk.csv)记录各组输入中插件改变基础 markdown-it 输出的数量。随插件提供的 CommonMark 样本输出相同。另测中日韩语料、变体选择符、非基本平面字符、表情及合成邻接组合。查表路径还将每个 Unicode 标量放到指定上下文，与插件比对通过。上下文并非任意组合的穷举。
- [局部计时](cjk-time.csv)按 scans 折算每次判断。先调用基础规则再按需回退的 selective 路径在标点和表情样本上重复工作。改用[分类表](classes.mjs)合并字符属性，标点样本中位数由插件的 135 纳秒降至 21 纳秒。
- [完整渲染](cjk-render.csv)按 repeats 折算 markdown-it 单篇 HTML 生成耗时。标点密集样本中位数由 684 微秒降至 523 微秒，混合样本由 858 微秒降至 709 微秒。测试使用重复段落，结果受预热及垃圾回收影响。原生、Wasm 和应用接入须分别验证。
- [生成器](build-classes.mjs)将相同的码点属性页合并。页索引与数据共 31616 字节，[构建](cjk-build.csv)中位数约 140 毫秒，生成放在构建阶段。运行时读取二进制视图。Unicode 数据及依赖更新后须重新生成与对照。

## 复现

Windows x64，Ryzen 7 7840H，Node.js 26.15.1，Unicode 17.0。按[标记对照](Delimiters.md)准备参照工具，把上述插件仓库放入 `.tmp/markdown-cjk-friendly`。在本目录按锁文件安装开发依赖，执行 `pnpm check:references`。单独测量时依次执行以下命令。各项耗时以微秒记录。

[分类表](cjk.bin)由 JS、原生与 Wasm 共用。生成器默认检查字节一致性。更新时执行 `node build-classes.mjs --write`，再跑引用对照和[跨端配对](../web/README.md)。

```powershell
node build-classes.mjs --sizes
node build-classes.mjs --bench
node cjk.mjs --verify --unicode
node cjk.mjs --bench
node cjk.mjs --render
```
