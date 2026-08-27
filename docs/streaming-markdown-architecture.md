# Markdown 流式渲染：架构补充

源文变长再 parse、替换同一范围——和「拼源文的粘贴」同一条路。真正不同的是未闭合语法：流式预览必须把标记符吃掉，只显示富文本效果。

## 两种「多次粘贴」

若每次粘贴都是把新文本拼进同一段 Markdown 源文再 parse，那确实和「源文变长」完全等价。不等价的是另一种：`parse(chunk)` 得到 IR 片段再插入——标记符在第一次 parse 时就被消费掉，第二次无法再和上一截配对。流式必须走前一种；日常富文本粘贴通常走后一种，因为文档里已经是 IR，不是 Markdown 源文。

- **编辑（已有）：** InputEvent → Op → apply。DOM 是视图。
- **粘贴 / 导入（已有）：** 完整 HTML / MD → parse → 片段 → insert Op。
- **流式（粘贴会话）：** 同一套 parse + replace，但未闭合的 `**` / `` ` `` / `#` / 围栏在预览里不能当字面量出现。

## 和用户粘贴真正不同的一点

CommonMark 把未闭合的 `**`、`` ` `` 当普通字符。用户粘贴 `**hel` 看到星号是合理的——这次粘贴已经结束。AI 的 `**hel` 后面还有 token，预览必须是加粗的 hel，不能闪出标记符。

| buffer | 粘贴（完整输入） | 流式预览 |
|--------|------------------|----------|
| `**hel` | 字面量 `**hel` | 加粗 hel，不显示 `*` |
| `` ```js\nco `` | 字面量围栏 + `co` | 代码块 `co`，不显示反引号 |
| `[ab](ht` | 字面量或半截链接语法 | 链接 ab，不显示 `[]()` |
| `**hello**` | 加粗 hello | 加粗 hello（已闭合，两者相同） |

闭合块仍走普通 parse。只对尚未闭合的尾部做试探：把开标记收成 Mark / 块类型，文本里不留下分隔符。`finish` 时用严格 parse 定稿，避免试探规则和 CommonMark 永久分叉。

## 粘贴会话上要加的簿记

| 点 | 为什么 | 做法 |
|----|--------|------|
| 流式会话，不是一次性 parse | token 到来时 Markdown 经常不闭合（`**`、围栏、表格行、链接） | MarkdownStream：buffer + 已提交节点 + 试探尾部 |
| 已提交 / 试探 分离 | 未闭合语法若当正式 IR，Schema 和最终定稿会对不上，画面会跳 | 闭合块（段落、围栏、标题）才 commit；尾部只读渲染，finish 时用同一 parser 重跑尾部并 normalize |
| 文档里的流式槽位 | AI 常插入现有文档中间，不能每次重 parse 整篇 | `Node::StreamSlot { id, committed, tail }`；只替换该槽，周围树不动 |
| 与定稿 parser 同一套 | 流式预览若用 JS markdown 库、定稿用 Rust，最后一帧会跳，且前后端会分叉 | `push` 与 `finish` 都走 blunt-core；试探模式只放宽未闭合，规则不另起炉灶 |
| 只读渲染路径 | 流式时不需要光标和 IME，contenteditable 会抢输入、把半成品当编辑 | IR → 视图 的只读 renderer；contenteditable 仅在槽位 finish 后接管 |
| WASM 边界要批 | 每 token 进 WASM 并序列化整棵 IR 会卡 | 按 rAF / 几十毫秒 / 块边界 flush；返回槽位 diff，不返回整篇 |
| 同步不要 per-token Op | 协作日志会被 token 打爆；中断重连也无法对齐 | 本地高频更新 IR；线上等 finish 后发一条 `replace(slot, fragment)`，或按块 checkpoint |
| 历史合并为一次 | 撤销不应一 token 一步 | `begin_stream` / `end_stream` 合成一个 undo step |

## 流式会话内部

| 阶段 | 输入 | IR 上发生什么 |
|------|------|----------------|
| begin | 插入点 + stream id | 放入 StreamSlot，该范围只读 |
| push | Markdown chunk（注意 UTF-8 截断） | 能闭合的块 append 进 `slot.committed`；tail 重 parse 为试探节点 |
| render | 槽位 diff | 只读视图 patch 该槽；不经 `beforeinput` |
| finish | 流结束或用户打断 | buffer 走完整 parse + normalize，slot 展开为普通节点，一条 replace 同步后端 |
| fail / abort | 取消生成 | 丢掉试探尾，committed 可保留或整槽删除，仍是一次历史记录 |

块级增量在 CommonMark 下是自然切分（空行、围栏闭合）。行内未闭合（粗体、链接、反引号）只留在 tail，不要提前写成正式 Mark。

## 容易做错的路

| 做法 | 问题 |
|------|------|
| 每个 chunk 当一次独立粘贴 | `parse("**hel")` 再 `parse("lo**")` 是两段字面量，不是加粗 hello |
| 把 AI 字符当用户输入，一个个 `insert_text` | 插进去的是 Markdown 源文，不是富文本 |
| 每 chunk 用 JS 库把全文转 HTML 再 `innerHTML` | 与内核 parser 分叉；DOM 变源 |
| 每 chunk 对整篇文档 parse | 大文档里插一段 AI 会把无关节点打乱 |
| 流式期间仍可编辑同一范围 | 用户 Op 与反复 replace 争用同一段 IR |

## 对现有分层的影响

Parser 不用改成另一种模型。粘贴已有 parse + replace；流式只是对同一 range 反复调用。需要记住的是源 buffer 和插入范围，以及把多次 replace 合成一次 undo / 一条同步。块级增量、试探尾部是性能与跳变上的优化，不是新的文档语义。
