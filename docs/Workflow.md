# 研究流程

- 先写问题、可推翻假设的条件和比较范围。查规范争议、源码版本、历史修复及回归案例，分清观察与推测。
- 主动查阅论文、前沿算法、经典方法和优秀实现。从输入、输出和必须保持的性质独立推导可行的算法与数据布局。用原型检验假设，先查分片、边界和反例，再比较复杂度、时延、内存与维护成本。
- 跨解析器对照先核对输出与错误，再按可比范围分别测量解析、输出和端到端成本。区分原生、脚本运行时和浏览器，保留负载记录与同源码复测，标明结论的不确定性。
- 固定语料、环境、构建与输出语义。保留复现命令、原始数据、重复测量波动、反例和适用范围。对候选做对照与消融。
- 用规范样例、差异、往返、模糊、属性、编辑轨迹及复杂度测试复核。决策记录取舍和重评条件，失败实验保留复现入口。

## 候选索引

- 语法和配对。Markdown.pl、cmark、cmark-gfm、markdown-it。
- 数据布局。MD4C、pulldown-cmark、comrak、Goldmark、Markdig。
- 状态机与复用。micromark、markdown-rs、Lezer Markdown、tree-sitter-markdown。
- 中文和编辑。Markdown CJK Friendly、Lute、ProseMirror、Lexical、Milkdown、CodeMirror。
