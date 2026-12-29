# Blunt

Blunt 研究解析技术，同时开发面向原生应用和浏览器的工业级 Markdown 解析器。当前用 [Rust 双向转换](experiments/convert/README.md)和[跨解析器对照](experiments/compare/README.md)验证自研内核。

- [项目范围](docs/Scope.md) · [当前进度](docs/Status.md) · [研究流程](docs/Workflow.md)
- [Ortok 接入验收](docs/Ortok.md) · [AI 流式解析](docs/Streaming.md) · [跨端实验](experiments/web/README.md)
- [历史资料](docs/archive/README.md)保存早期文档引擎设计，仅供查证。

用 PowerShell 7.4 及以上运行 `./experiments/check.ps1 -RustOnly` 验证原生实验。按[追加输入](experiments/stream/README.md)和[跨端实验](experiments/web/README.md)准备依赖后可去掉 `-RustOnly`。备好[双向语料](experiments/convert/README.md)、[参照工具](experiments/stream/Delimiters.md)、[中日韩语料](experiments/stream/Cjk.md)和同级 [Ortok](experiments/ortok/README.md) 后可加 `-References -Ortok`。浏览器检查与性能测量按实验文档单独运行。
