# 主流富文本：编辑闭环与粘贴

日常输入走「动作 → 变换 → 文档模型」；粘贴是另一条入口：先导入成文档片段，再当一次插入变换写进去。

## 粘贴是什么

既不是普通按键，也不是把整篇文档重新 parse。它是导入（clipboard → 文档片段）加上一次编辑（replace selection）。同源粘贴优先走内部格式，跨应用粘贴才走 HTML 解析。

## 日常编辑：动作 → Op / Transaction

文档树是源。按键、删除、加粗走 `beforeinput` / 命令，直接生成变换并 apply。DOM 按新状态 patch，不从 `innerHTML` 重建整棵树。

IME 组合输入是例外：短暂允许浏览器改 DOM，`compositionend` 后再把这一段收成变换。

## 粘贴：导入 → 插入

拦截 paste，读 `clipboardData`。能识别内部 MIME 就反序列化成片段；否则把 HTML / 纯文本 parse 进 Schema，再 replace 当前选区。

解析只发生在「剪贴板文本 → 片段」这一步，随后与一次 insert 没有区别。

## 几家主流怎么做

| 编辑器 | 文档模型 | 日常输入 | 粘贴 |
|--------|----------|----------|------|
| ProseMirror / Tiptap | Node 树 + Schema；变换叫 Transaction / Step | 拦截输入生成 Step；IME 时用 DOM observer 把局部变化收成 Step | `handlePaste`：优先内部 slice，否则 parse HTML → Slice → replace |
| Lexical | 不可变 EditorState / Node | `editor.update()` 产出新 state，再 reconcile DOM | HTML / plain importer 建成节点，再 `insertNodes` |
| Slate | JSON 节点树；变换就是 Operation | `beforeinput` → `insert_text` / `split_node` 等 | `deserialize(HTML)` → 节点 → `insert_fragment` |
| Quill | 文档本身是 Delta（retain / insert / delete） | 输入直接变成 Delta | clipboard matcher 把 HTML 收成 Delta 再 compose |
| Google Docs 一类 | 自绘，不用 contenteditable | 全部是自有 Op，DOM 不参与 | 剪贴板 HTML / RTF 进内部 importer，再插 Op |

共同点：模型是源；粘贴都有单独的 importer，不会把粘贴当成普通按键，也不会事后读整页 DOM 当真相。

## 粘贴的实际顺序

| 顺序 | 做什么 | 算哪一类 |
|------|--------|----------|
| 1 | `preventDefault`，不让浏览器自己插 HTML | 拦截 |
| 2a | 同源：读自定义 MIME（内部 JSON / slice / Delta） | 反序列化，不是 HTML parse |
| 2b | 跨应用：读 `text/html` 或 `text/plain`，经 Schema 过滤 | Parse / import |
| 3 | 得到文档片段（合法节点，不是整篇文档） | IR 片段 |
| 4 | `replaceSelection(fragment)` | 一次普通 Op / Transaction |

## 对 Blunt 的含义

内核需要两套入口：`apply_op` 处理日常编辑；`parse_html` / `parse_markdown` 只给粘贴和导入用。粘贴产出的是片段，插入动作本身仍是 Op。前后端共用的是这两套代码，而不是让前端去读 DOM。
