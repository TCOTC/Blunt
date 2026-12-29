from hashlib import sha256


SIZES = (16, 64, 256, 1024)


def _ticks(width: int, n: int) -> tuple[str, str]:
    fence = "`" * width
    body = f"x{fence[:-1]}y"
    return (
        "例 " + f"{fence}{body}{fence} " * n + "end\n",
        "<p>例 " + f"<code>{body}</code> " * n + "end</p>\n",
    )


def _references(n: int, map_first: bool = False) -> tuple[str, str]:
    links = "".join(f"[站][s{i:04}] [图][map] [换][s{i:04}] " for i in range(n))
    definitions = "".join(f"[s{i:04}]: /{i:04}\n" for i in reversed(range(n)))
    shared = "[map]: /m\n"
    definitions = shared + definitions if map_first else definitions + shared
    html = "".join(
        f'<a href="/{i:04}">站</a> <a href="/m">图</a> <a href="/{i:04}">换</a> '
        for i in range(n)
    )
    return links + "end\n\n" + definitions, f"<p>{html}end</p>\n"


def _series(n: int) -> dict[str, tuple[str, str]]:
    return {
        "mismatch": (
            "**Plan** " + "*wait_ [stop " * n + "`end`\n",
            "<p><strong>Plan</strong> " + "*wait_ [stop " * n + "<code>end</code></p>\n",
        ),
        "pseudo": (
            "按 " + "<kbd=Esc> <code?> <kbd>Enter</kbd> " * n + "完成\n",
            "<p>按 " + "&lt;kbd=Esc&gt; &lt;code?&gt; <kbd>Enter</kbd> " * n + "完成</p>\n",
        ),
        "ticks": _ticks(24, n),
        "refs": _references(n),
        "items": (
            "- 查 ``a`b``，按 <code>Ctrl + K</code> 打开 *目录*\n" * n,
            "<ul>\n" + "<li>查 <code>a`b</code>，按 <code>Ctrl + K</code> 打开 <em>目录</em></li>\n" * n + "</ul>\n",
        ),
        "quotes": (
            "[站](/s '" + '"A" & "B" ' * n + "end')\n",
            '<p><a href="/s" title="' + "&quot;A&quot; &amp; &quot;B&quot; " * n + 'end">站</a></p>\n',
        ),
    }


def cases(sizes=SIZES) -> dict[str, tuple[str, str]]:
    return {
        f"scale_{family}_{n}": sample
        for n in sizes
        for family, sample in _series(n).items()
    }


def controls(sizes=SIZES) -> dict[str, tuple[str, str]]:
    return {f"scale_first_{n}": _references(n, map_first=True) for n in sizes}


def probes() -> dict[str, tuple[str, str]]:
    return {
        **{f"tick_limit_{width}": _ticks(width, 1) for width in (32, 33, 80, 81, 1000, 1001)},
        **{
            f"tick_after_unclosed_{width}": (
                f"例 `a {fence}x{fence} end\n",
                "<p>例 `a <code>x</code> end</p>\n",
            )
            for width in (31, 32, 33)
            for fence in ("`" * width,)
        },
        "text_quotes": ('值 "A" & "B"\n', '<p>值 "A" &amp; "B"</p>\n'),
        "item_lines": (
            "- 例 <code>a\n  b</code> 后\n- 尾\n",
            "<ul>\n<li>例 <code>a\nb</code> 后</li>\n<li>尾</li>\n</ul>\n",
        ),
    }


def eligible(rows, engines, sizes=SIZES, paired=False) -> list[str]:
    engines = set(engines)
    if not engines:
        raise ValueError("empty engine selection")
    samples = cases(sizes)
    if paired:
        samples.update(controls(sizes))
    passed = {name: set() for name in samples}
    seen = set()
    for row in rows:
        name, engine = row["case"], row["engine"]
        if name not in samples or engine not in engines:
            continue
        if (name, engine) in seen:
            raise ValueError(f"duplicate {name} {engine}")
        seen.add((name, engine))
        source, html = samples[name]
        if (
            row["status"] == "exact"
            and row["input_sha256"] == sha256(source.encode()).hexdigest()
            and row["actual"] == row["expected"] == sha256(html.encode()).hexdigest()
        ):
            passed[name].add(engine)
    excluded = {name.rsplit("_", 1)[0] for name, ids in passed.items() if ids != engines}
    if paired and excluded.intersection({"scale_first", "scale_refs"}):
        excluded.update({"scale_first", "scale_refs"})
    return [name for name in samples if name.rsplit("_", 1)[0] not in excluded]
