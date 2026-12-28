# 研究流程

- 先写问题、可推翻假设的条件和比较范围。查规范争议、源码版本、历史修复及回归案例，分清观察与推测。
- 从输入、输出和必须保持的性质独立推导实现。把已有项目作为对照，主动寻找语义等效的算法与数据布局。先查分片、边界和反例，再比较复杂度、时延、内存与维护成本。
- 固定语料、环境、构建与输出语义。保留复现命令、原始数据、重复测量波动、反例和适用范围。对候选做对照与消融。
- 用规范样例、差异、往返、模糊、属性、编辑轨迹及复杂度测试复核。决策记录取舍和重评条件，失败实验保留复现入口。

## 候选索引

- 语法和配对。Markdown.pl、cmark、cmark-gfm、markdown-it。
- 数据布局。MD4C、pulldown-cmark、comrak、Goldmark、Markdig。
- 状态机与复用。micromark、markdown-rs、Lezer Markdown、tree-sitter-markdown。
- 中文和编辑。Markdown CJK Friendly、Lute、ProseMirror、Lexical、Milkdown、CodeMirror。
