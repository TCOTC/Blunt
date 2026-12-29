def cases() -> dict[str, tuple[str, str]]:
    plain = "The last train leaves at midnight. The next train arrives just before sunrise."
    mixed = "车站显示的 local time 采用二十四小时制。Check the platform before boarding."
    return {
        "short": (
            "按 `Esc` 返回 [目录](/index)。",
            '<p>按 <code>Esc</code> 返回 <a href="/index">目录</a>。</p>\n',
        ),
        "plain": (
            (plain + "\n\n") * 48,
            f"<p>{plain}</p>\n" * 48,
        ),
        "bilingual": (
            (mixed + "\n\n") * 320,
            f"<p>{mixed}</p>\n" * 320,
        ),
        "inline_tags": (
            "按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 查找 **站名**，再点击 [换乘](/map)。\n\n" * 256,
            '<p>按 <kbd>Ctrl</kbd> + <kbd>F</kbd> 查找 <strong>站名</strong>，再点击 <a href="/map">换乘</a>。</p>\n' * 256,
        ),
        "references": (
            "[站名][stop] 或 [时刻表][schedule]，请按 `Enter`。\n\n" * 256
            + "[stop]: /stop\n[schedule]: /schedule\n",
            '<p><a href="/stop">站名</a> 或 <a href="/schedule">时刻表</a>，请按 <code>Enter</code>。</p>\n' * 256,
        ),
        "headings": (
            "".join(f"## Route {n}\n\n### 站台与换乘\n\n" for n in range(1, 65)),
            "".join(f"<h2>Route {n}</h2>\n<h3>站台与换乘</h3>\n" for n in range(1, 65)),
        ),
        "links": (
            "".join(
                f"[Route {n}](/route/{n}) · [时刻表](/schedule/{n})\n\n"
                for n in range(1, 513)
            ),
            "".join(
                f'<p><a href="/route/{n}">Route {n}</a> · <a href="/schedule/{n}">时刻表</a></p>\n'
                for n in range(1, 513)
            ),
        ),
        "inline_code": (
            "使用 `route_id` 查询 `next_stop()`，示例为 `a * b`。\n\n" * 512,
            "<p>使用 <code>route_id</code> 查询 <code>next_stop()</code>，示例为 <code>a * b</code>。</p>\n" * 512,
        ),
        "lists_quotes": (
            "> 换乘提示\n\n- Leave the train\n- Walk to platform B\n- 等候下一班车\n\n" * 320,
            (
                "<blockquote>\n<p>换乘提示</p>\n</blockquote>\n"
                "<ul>\n<li>Leave the train</li>\n<li>Walk to platform B</li>\n<li>等候下一班车</li>\n</ul>\n"
            ) * 320,
        ),
        "mixed": (
            "".join(
                f"## Route {n}\n\n"
                f"请在 **出发前** 查看 [时刻表](/route/{n})，并记下 `train_id`。\n\n"
                "> Allow extra time for transfers.\n\n"
                "- Check the *platform* number\n- 确认方向\n\n"
                "```text\nNorth Station -> South Station\n```\n\n"
                for n in range(1, 257)
            ),
            "".join(
                f"<h2>Route {n}</h2>\n"
                f'<p>请在 <strong>出发前</strong> 查看 <a href="/route/{n}">时刻表</a>，并记下 <code>train_id</code>。</p>\n'
                "<blockquote>\n<p>Allow extra time for transfers.</p>\n</blockquote>\n"
                "<ul>\n<li>Check the <em>platform</em> number</li>\n<li>确认方向</li>\n</ul>\n"
                '<pre><code class="language-text">North Station -&gt; South Station\n</code></pre>\n'
                for n in range(1, 257)
            ),
        ),
    }


def probes() -> dict[str, tuple[str, str]]:
    return {
        "crlf": ("A\r\nB  \r\nC\r\n", "<p>A\nB<br />\nC</p>\n"),
        "reference": (
            "参见 [说明][r]。\n\n[r]: /doc \"Route\"\n",
            '<p>参见 <a href="/doc" title="Route">说明</a>。</p>\n',
        ),
        "strike": ("保留 ~~旧站名~~ 供检索。\n", "<p>保留 <del>旧站名</del> 供检索。</p>\n"),
        "table": (
            "| 站台 | 方向 |\n| --- | --- |\n| B | North |\n",
            "<table><thead><tr><th>站台</th><th>方向</th></tr></thead><tbody>\n"
            "<tr><td>B</td><td>North</td></tr>\n</tbody></table>\n",
        ),
        "inline_html": (
            "按 <kbd>Ctrl + **C**</kbd> 复制。\n",
            "<p>按 <kbd>Ctrl + <strong>C</strong></kbd> 复制。</p>\n",
        ),
        "separate_keys": (
            "<kbd>*</kbd> 与 <kbd>*</kbd>\n",
            "<p><kbd>*</kbd> 与 <kbd>*</kbd></p>\n",
        ),
        "literal_code": ("显示 <code>*x*</code>。\n", "<p>显示 <code>*x*</code>。</p>\n"),
        "ipv6": (
            "[站点](https://[::1]:8443/doc)\n",
            '<p><a href="https://[::1]:8443/doc">站点</a></p>\n',
        ),
    }
