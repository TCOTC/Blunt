# 前后端通信：IR 快照 vs Op log

内核里两者都存在：IR 是文档状态，Op 是对状态的变换。真正要选的是网络协议传哪一种。

## 结论

共用 IR 不等于每次把整棵树打过网络。IR 是内存模型和权威快照：打开时拉一次，服务端 apply 之后自己落盘。同步走 Op——客户端只传变更，服务端用同一套 `apply_op` 得到新树。整棵 IR 出现在线上的时机只有：首次创建、打开文档、断线后重新对齐。

## IR JSON（状态）

一次请求携带完整文档树。服务端反序列化后做 Schema 校验，再持久化或导出。

```json
{
  "type": "doc",
  "content": [
    {
      "type": "paragraph",
      "content": [{ "type": "text", "text": "Hello" }]
    }
  ]
}
```

适合打开、新建、导出、断线对齐。不适合作为编辑过程中的同步载荷——那是在传结果而不是传变更。

## Op log（变换）

一次请求只携带相对某次 revision 的增量操作。服务端在已有文档上 apply，再校验结果树。

```json
[{ "op": "insert", "pos": 12, "text": " world" }]
```

适合协同、自动保存、审计回放。载荷小，但必须对齐 base revision，并处理乱序与去重。

## 编辑闭环：不是每次解析

传 Op 不要求前端反复 parse。IR 在打开时反序列化进 WASM 内存，之后一直作为工作副本。输入生成 Op，本地 apply 得到新树，再把同一批 Op 发给服务端。Parse 只出现在打开源文、粘贴 HTML、导入 Markdown 这类「外部文本 → 树」的入口。

| 步骤 | 前端 | 后端 |
|------|------|------|
| 打开 | GET IR，反序列化进内存（一次） | 读出已存的 IR 快照 |
| 按键 / 选区操作 | InputEvent → Op → `apply_op`（内存中的 IR） | 不参与 |
| 同步 | 发送 `{ base, ops }`，不发送整棵树 | `apply_op` → validate → 落盘 IR |
| 粘贴 / 导入 | 这时才 parse（HTML/MD → IR 或 Op） | 同样用内核 parse，语义一致 |

## 对照

| 维度 | IR 快照 | Op log |
|------|---------|--------|
| 协议对象 | 完整文档树 | 增量变换序列 |
| 语义 | 文档是什么 | 文档如何变成这样 |
| 请求自包含 | 是，单次 PUT/POST 即可 | 否，依赖共享 base revision |
| 载荷规模 | 随文档大小线性增长 | 随本次编辑量增长 |
| 并发写入 | Last-write-wins，易丢改 | 可 rebase / OT / CRDT |
| 校验 | 直接 `validate(tree)` | 校验 op，apply 后再 `validate(tree)` |
| 持久化 | 直接存快照 | 事件溯源；需定期 compact 成快照 |
| 冷启动 / 加载 | 一次反序列化 | 快照 + replay；纯 log 很慢 |
| 审计 / 时间旅行 | 无，除非另存历史版本 | 天然支持 |
| 失败重试 | 幂等 PUT 即可 | 需要序号或幂等键去重 |
| 导出 PDF / Markdown | 直接从树导出 | 必须先 apply 得到 IR |
| 实现复杂度 | 低 | 高（序号、ack、乱序、压缩） |

## 按场景怎么选

| 场景 | 线上协议 | 原因 |
|------|----------|------|
| 打开文档 / 刷新 | IR | 必须拿到完整状态才能渲染 |
| 新建 / 导入 | IR | 服务端还没有这份文档，只能给初始快照 |
| 编辑中的保存 / 同步 | Op + base revision | 双方已有同一份树，只传变更 |
| 导出、索引、权限检查 | 服务端本地 IR | 这些操作消费的是树，不必再从客户端上传 |
| 断线重连 / apply 失败 | GET IR 再对齐 | 用快照重建共同起点，然后继续发 Op |
| 多人协同 / 审计回放 | Op（或 CRDT）+ 服务端 IR 检查点 | 增量合并与过程记录 |

## 推荐落地顺序

**现在。** 内核实现 IR 与 `apply_op`。打开拉 IR；本地编辑只走 WASM；保存发 `{ base, ops }`，服务端 apply 后自己持久化 IR。

**单人自动保存。** 会话内发 Op，服务端 apply 后写回 IR。断线重连用 IR 快照对齐，不在网络上长期堆积 log。

**协同之后。** Op（或直接上 loro / automerge）作为实时通道；IR 仍是权威快照，用于加载、校验、导出和 log compact。

## 混合协议（目标形态）

- 加载：`GET snapshot`（IR + revision）
- 同步：`POST ops`（base revision + 增量）
- 检查点由服务端在 apply 之后写入，客户端不必再 PUT 整棵树
- 导出与校验始终针对服务端持有的 IR
- 不以 HTML / Markdown 作为内部协议

`load = IR` · `live = Op` · `checkpoint = 服务端 IR` · `export = IR`
