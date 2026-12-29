document.querySelector(".controls").replaceChildren(result)
position.disabled = true
compare.hidden = true
const animate = !reducedMotion.matches

function ensure(ok, message) {
  if (!ok) throw new Error(message)
}

function begin(text) {
  source = text
  const parts = text.split("**")
  lead = parts[0]
  body = parts[1] ?? ""
  closed = parts.length === 3
  end = lead.length + body.length + 4
  position.max = source.length
  position.value = 0
  seek()
}

function receive(prefix, paint = false) {
  ensure(source.startsWith(prefix), "输入前缀不符")
  position.value = prefix.length
  show()
  if (paint) appendConfirmed(target, animate)
}

async function settled(expected) {
  const spans = [...confirmed.querySelectorAll(".incoming")]
  await Promise.all(spans.map(span => new Promise((resolve, reject) => {
    span.addEventListener("animationend", resolve, { once: true })
    span.addEventListener("animationcancel", () => reject(new Error("淡入被取消")), { once: true })
  })))
  ensure(!confirmed.querySelector(".incoming"), "淡入节点未清理")
  ensure(confirmed.textContent === expected, "显示文字不符 · " + confirmed.textContent)
}

async function verifyPreview() {
  ensure(live && !document.hidden, "请在前台刷新核对页面")
  const accent = "e" + "\u0301".repeat(8)
  const prefix = accent + "👩‍💻🇨🇳"
  begin(prefix + "，**加粗**。")
  receive("e", true)
  const first = confirmed.firstChild
  ensure(!animate || first.classList?.contains("incoming"), "未进入淡入路径")
  receive("e\u0301\u0301")
  receive(accent)
  ensure(confirmed.firstChild === first && first.textContent === accent, "已显示字素未就地补齐")
  await settled(accent)

  receive(accent + "👩", true)
  receive(accent + "👩‍")
  receive(accent + "👩‍💻")
  receive(accent + "👩‍💻🇨", true)
  receive(prefix)
  ensure(shown === 3 && target === shown, "表情拆分")
  await settled(prefix)
  receive(source)
  finish()
  ensure(shown === target, "定稿时仍有积压")
  await settled(prefix + "，加粗。")
  ensure(confirmed.querySelector("strong")?.textContent === "加粗", "格式边界偏移")

  begin("e\u0301**甲**\u0301乙")
  receive("e", true)
  receive("e\u0301**甲")
  updateDelay()
  ensure(select("delay").textContent.includes("等待确认"), "等待状态混用了字素和 UTF-16 长度")
  if (animate) {
    const span = confirmed.firstChild
    const [animation] = span.getAnimations()
    ensure(animation, "未启动淡入")
    await animation.ready
    const cancelled = new Promise(resolve => span.addEventListener("animationcancel", resolve, { once: true }))
    span.style.animation = "none"
    await cancelled
    ensure(!confirmed.querySelector(".incoming"), "取消后残留淡入节点")
  }
  receive(source)
  finish()
  await settled("e\u0301甲\u0301乙")
  ensure(confirmed.querySelector("strong")?.textContent === "甲", "尾部组合标记跨入加粗")

  begin("e\u0301[**甲**后")
  receive("e", true)
  receive("e\u0301[**甲**")
  ensure(confirmed.textContent === "e\u0301" && target === 1, "稳定前缀未及时补齐")
  receive(source)
  finish()
  await settled("e\u0301[甲后")

  begin("甲e\u0301。")
  receive("甲")
  appendConfirmed(target, false)
  receive("甲e")
  receive("甲e\u0301")
  ensure(confirmed.textContent === "甲", "未显示字素提前写入")
  appendConfirmed(target, false)
  await settled("甲e\u0301")

  const broken = "前**未\r\n"
  const open = broken + "\r\n**新"
  const backlog = "🌏".repeat(64) + "e"
  const close = open + "**" + backlog
  const marks = "\u0301".repeat(64)
  begin(close + marks + "[尾")
  receive(broken, true)
  updateDelay()
  ensure(shown === target && select("delay").textContent === "已同步", "换行后仍在等待旧标记")
  ensure(select("status").textContent === "正在接收正文", "跨行保留了旧的加粗状态")
  receive(open)
  updateDelay()
  ensure(select("delay").textContent.includes("等待确认 3 字符"), "新块等待量包含前文")
  receive(close)
  const pending = 2 + [...backlog].length
  ensure(target - shown === pending, "加粗闭合后积压计数错误")
  receive(close + marks + "[")
  updateDelay()
  ensure(target - shown === pending && confirmed.textContent === broken, "队列末字提前显示")
  ensure(select("delay").textContent === `待显示 ${pending} 字 · 等待确认 1 字符`, "解析等待和显示积压混淆")
  receive(source)
  finish()
  ensure(shown === target && select("delay").textContent === "已同步", "定稿队列未清空")
  await settled(broken + "\r\n新" + backlog + marks + "[尾")
  ensure(confirmed.querySelectorAll("strong").length === 1 && bold?.textContent === "新", "加粗跨越了换行")

  begin("中\r\n🌏")
  receive("中\r")
  appendConfirmed(target, false)
  receive("中\r\n")
  receive("中\r\n\ud83c")
  ensure(shown === 2 && confirmed.textContent === "中\r\n", "换行或代理项处理错误")
  const previous = preview
  begin("新文本")
  previous.advance("中\r\n🌏", true)
  ensure(previous.characters.join("") === "中\r\n", "旧会话仍可写入")
  receive(source)
  finish()
  await settled(source)
  ensure(animate !== reducedMotion.matches && !document.hidden, "显示条件变化，请在前台刷新")
}

let watchdog
try {
  const timeout = new Promise((_, reject) => {
    watchdog = setTimeout(() => reject(new Error("等待动画结束超时，请在前台刷新")), 5000)
  })
  await Promise.race([verifyPreview(), timeout])
  result.textContent = animate ? "通过 · 淡入与直接写入" : "通过 · 减少动态效果"
} finally {
  clearTimeout(watchdog)
  preview?.dispose()
}
