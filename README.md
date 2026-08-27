# Blunt

> /blʌnt/ —— 重剑无锋，大巧不工。
>
> A document engine where the edge is not the point.

Rust 实现的富文本文档引擎。文档模型、解析、规范化与变换集中在同一内核中，分别编译为 WASM（前端）与 native library（后端），保证编辑与解析语义一致。

## 架构

```
Browser
  contenteditable  ── ops ─────────┐
  只读视图         ← slot diff ─────┤
  AI Markdown chunk ───────────────┤
                                   ▼
                              blunt-core
                       IR · Parser · Transform · Schema
                                   │
                                   ├── wasm  → 前端编辑 / 流式预览
                                   └── lib   → 后端校验 / 持久化 / 导出
```

内核负责 IR、解析、规范化、Op/Transform 与 Schema 校验。浏览器层处理光标、选区与 IME；服务端处理持久化、权限与导出。视图除 contenteditable 外，还要能按 IR 做只读渲染（流式预览不必走编辑表面）。

入口仍是两条：编辑（动作 → Op），以及粘贴 / 导入（Markdown / HTML → parse → 片段 → replace）。AI 流式复用后者的「源文变长再 parse」；未闭合标记符在预览中必须被吃掉，不能按 CommonMark 显示成字面量。打开与权威快照是 IR；增量同步走 Op（服务端 apply 后自行落盘）。不以 HTML / Markdown 作为内部协议。

## 项目结构

```
blunt/
├── crates/
│   ├── blunt-core/      # IR + parser + transform
│   ├── blunt-wasm/      # wasm-bindgen 绑定
│   └── blunt-server/    # 后端示例
├── web/                 # 前端
└── README.md
```

## 状态

早期设计阶段。下一步：定义最小 IR（`Paragraph` / `Text` / `Bold`）并在 Rust 中落地。
