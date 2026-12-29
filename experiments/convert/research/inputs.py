from __future__ import annotations

import argparse
import csv
import hashlib
import runpy
from pathlib import Path


def markdown_cases() -> dict[str, str]:
    local = "*<u>*+*</u>*"
    mixed = "*<u>*+*</u>* _<u>_+_</u>_ ~~<sup>~+~</sup>~~"
    deep = "*<u>" * 256 + "*+*" + "</u>*" * 256
    label = "<kbd>`</kbd> 和 <kbd>`</kbd>"
    cases = {
        "common_plain.md": "按 **Ctrl** 打开 [页面](/x)，输入 `ab`。\n\n" * 512,
        "common_mixed.md": "<kbd>`Ctrl`</kbd> 和 [<sup>1</sup>](/x)\n\n" * 1024,
        "common_keys.md": "按 **<kbd>Ctrl</kbd>** 和 <kbd>C</kbd>，x<sup>2</sup>。\n\n" * 512,
        "styles_deep.md": (deep + "\n\n") * 8,
        "styles_dense.md": (mixed + " ") * 512,
        "styles_wide.md": "<kbd>*</kbd> " + "<u>*+*</u>" * 2048,
        "styles_once.md": deep,
        "styles_paragraphs.md": (local + "\n\n") * 512,
        "styles_short.md": local,
        "tight_many.md": "- <code>a\n  " + "*字* 乙 " * 4096 + "</code>",
        "tight_multi.md": "- <code>a\n" + "  **中文** 与 _乙_ 和 [示例](/x)\n" * 768 + "  末尾</code>。",
        "tight_quote.md": "> - <code>前\n" + ">   *字* 乙\n" * 1536 + ">   末尾</code>",
        "tight_simple.md": "- <code>甲\n" + "  普通正文 mixed 123 与中文段落。\n" * 256 + "  </code>",
        "tight_late.md": "- <code>x\n" + "  *甲* 乙\n" * 1024 + "  # 标题</code>",
        "tight_external.md": "- <code>a\n  " + "*x* " * 2048 + "\n  - 子项</code>",
        "refs_static.md": "参见 [<sup>1</sup>][ref]。\n\n" * 1024 + '[ref]: /doc "文档"',
        "refs_original.md": f"参见 [{label}]。\n\n" * 1024 + f'[{label}]: /doc "文档"',
        "refs_many.md": "".join(f"参见 [{i}{label}]。\n\n" for i in range(512))
        + "".join(f"[{i}{label}]: /{i}\n" for i in range(512)),
        "refs_bigtable.md": f'参见 [{label}]。\n\n[{label}]: /doc "文档"\n'
        + "".join(f'[note{i}]: /doc/{i} "文章 {i}"\n' for i in range(2048)),
    }
    paragraphs = {
        "pure": "沿线河道，两岸种满树木。",
        "em": "**人** *我们*。",
        "code": "输入 `ab`，按 `Esc` 返回。",
        "link": "请阅读 [页面](/x) 和 [目录](/index) 后继续。",
        "mix": "单击 **确定** 后返回 [目录](/index)。",
    }
    for count in (1, 512):
        for name, text in paragraphs.items():
            cases[f"simple_{name}_{count}.md"] = "\n\n".join([text] * count)
        body = "沿线河道，两岸种满了树木。\n\n" * count
        cases[f"simple_early_{count}.md"] = "# late\n" + body
        cases[f"simple_late_{count}.md"] = body + "# late\n"
        tagged = "## <kbd>F</kbd> 查找\n请查看 **站名** 和 [换乘](/map)。\n\n" * count
        cases[f"simple_heading_tags_{count}.md"] = tagged
        cases[f"simple_early_list_{count}.md"] = "- item\n\n" + tagged
        cases[f"simple_late_list_{count}.md"] = tagged + "- item\n\n"
        loose = "- item\n\n- next\n\n"
        cases[f"simple_early_loose_{count}.md"] = loose + tagged
        cases[f"simple_late_loose_{count}.md"] = tagged + loose
    for name, marker in (("dash", "- "), ("star", "*   "), ("plus", "+    ")):
        indent = " " * len(marker)
        items = f"{marker}站点 *东门*\n{indent}行车时间\n" * 512
        cases[f"list_{name}.md"] = items
        cases[f"list_{name}_loose.md"] = items + f"\n{marker}末班车\n"
    item = '- ![' + '"' * 16_384 + ']()\n'
    cases["list_escape.md"] = item + "\n- a"
    cases["list_escape_miss.md"] = item + "\n- _"
    cases["list_star_miss.md"] = cases["list_star_loose.md"] + "    _"
    cases["list_star_first.md"] = "*   末班车\n\n" + cases["list_star.md"]
    quotes = "> `&`\n\n" * 14_286
    for name, suffix in (("stray", "]:"), ("incomplete", "[x]:"), ("definition", "[x]: /a")):
        cases[f"guard_{name}.md"] = quotes + suffix
    uses = "[a][k] " * 512 + "end\n\n"
    for name, tail in (
        ("single", "[k]: /route"),
        ("missing", "[z]: /route"),
        ("late", "_unhandled_\n\n[k]: /route"),
        ("fenced", "~~~\n\n[k]: /route"),
        ("amplified", "~~~\n\n[k]: /" + "u" * 511),
        ("oversized", "~~~\n\n[k]: /" + "u" * 65_536),
        ("long_text", "~~~\n\n" + "x" * 65_536),
    ):
        cases[f"ref_{name}.md"] = uses + tail
    for width in (1, 8, 32, 256):
        definitions = "".join(f"[{i}]: /{i}\n" for i in range(width))
        cases[f"ref_last_{width}.md"] = uses + definitions + "[k]: /route\n"
        cases[f"ref_first_{width}.md"] = uses + "[k]: /route\n" + definitions
    cases["ref_code.md"] = "[`v2.1`][ref]。\n\n" * 512 + "[ref]: /faq"
    repeated = "[][k]" * 1024 + "\n\n"
    shadowed = "[a]: /\n" * 584
    cases["ref_duplicate_last.md"] = repeated + shadowed + "[k]: /"
    cases["ref_duplicate_first.md"] = repeated + "[k]: /\n" + shadowed.rstrip("\n")
    cases["ref_shadowed.md"] = "[][x]" * 142 + '\n\n[x]: /v "t"\n\n[x]: ' + "'" * 704
    for count in (3, 4):
        cases[f"ref_cap_{count}.md"] = "a" * count + "[][x]" * 2 + "\n\n[x]: " + "'" * 14
    links = "打开 [地图](/map)，按 **确认**，查看 `A`。\n\n" * 512
    for name, block in (
        ("break", "<br>\n\n"),
        ("inside", '<p align="center">\n<br>\n</p>\n\n'),
        ("literal", "~~~md\n<br>\n~~~\n\n"),
        ("outside", "<!-- -->\n<br>\n\n"),
    ):
        cases[f"{name}_early.md"] = block + links
        cases[f"{name}_late.md"] = links + block
    cases["outside_middle.md"] = "<!-- -->\n\n" + links + "<br>\n\n" + links * 2
    stars = "*" * 16_384
    cases["break_title.md"] = '<!-- -->\n\n[x]: /u "a' + stars + '<br>\nb"\n\n' + "p" * (len(stars) + 32)
    cases["break_table.md"] = "<!-- -->\n\n" + "|" * 514 + "\n" + "-|" * 512 + "-\n" + "||\n" * 64 + "<br>\n\n" + links
    cases["break_dense.md"] = ("<br>\n\n" + paragraphs["mix"] + "\n\n") * 512
    line = paragraphs["pure"] * 2048 + "\n"
    for name, prefix in (("plain", ""), ("heading", "# "), ("list", "- ")):
        cases[f"simple_long_{name}.md"] = prefix + line
    wide = "例 ``x`y`` 正文。\n\n" * 512
    cases["multi_direct.md"] = wide
    for position in ("early", "late"):
        extra = "例 `` x`y `` 正文。\n\n"
        cases[f"multi_{position}.md"] = extra + wide if position == "early" else wide + extra
    fence = "`" * 24
    inner = "`" * 11
    cases["multi_two_inner.md"] = "例 " + f"{fence}x{inner}z{inner}y{fence} " * 1024 + "end\n"
    return cases


def html_cases() -> dict[str, str]:
    para = '<p>段落中的 <strong>重点</strong> 和 <a href="/x">链接</a>。</p>\n'
    item = "<li>列表项 <strong>粗体</strong> 和正文</li>\n"
    direct = para * 768
    crlf = direct.replace("\n", "\r\n")
    cases = {
        "import_short.html": para,
        "import_direct.html": direct,
        "import_direct_crlf.html": crlf,
        "import_complex.html": ("<h2>标题</h2>\n" + para * 4 + "<ul>\n" + item * 4 + "</ul>\n") * 96,
        "import_list.html": "<ul>\n" + item * 1024 + "</ul>\n",
        "import_entity.html": ("<p>甲 &amp; 乙</p>\n" + para) * 512,
        "import_ordered.html": '<ol start="5">\n' + item * 1024 + "</ol>\n",
        "import_heading.html": ("<h2>常用词</h2>\n" + para * 3) * 256,
    }
    unit = (
        '<ol start="9">\n<li><p>运行命令</p>\n'
        '<pre><code class="language-rust">a &lt; b &amp;&amp; x\n</code></pre>\n'
        '<ul><li>检查输出</li></ul>\n</li>\n<li><p>完成</p></li>\n</ol>\n'
    )
    variant = unit.replace("</code>", "</CODE>")
    body = unit * 255
    cases["import_code_list.html"] = body + unit
    cases["import_code_list_early.html"] = variant + body
    cases["import_code_list_late.html"] = body + variant
    for name, text in {
        "words": "This is an ordinary paragraph with a few punctuation marks. ",
        "han": "普通中文段落覆盖连续文字与标点。",
        "spaces": "甲  乙 \t 丙\n 丁   ",
        "marks": "1. x + 2) y * z | p &amp; q ",
    }.items():
        cases[f"import_run_{name}.html"] = ("<p>" + text * 32 + "</p>\n") * 32
    for name, unsupported, equivalent in (
        ("span", "<span>tail</span>", "tail"),
        ("unknown", "tail &nbsp;", "tail \u00a0"),
    ):
        tail = f"<p>{unsupported}</p>"
        cases[f"import_late_{name}.html"] = crlf + tail
        cases[f"import_late_{name}_lf.html"] = direct + tail
        cases[f"import_early_{name}_lf.html"] = tail + "\n" + direct.removesuffix("\n")
        cases[f"import_direct_{name}_lf.html"] = direct + f"<p>{equivalent}</p>"
    return cases


def synthetic(experiments: Path) -> dict[str, str]:
    cases = markdown_cases() | html_cases()
    cross = runpy.run_path(str(experiments / "compare/corpus.py"))["cases"]()
    for name, (markdown, _) in cross.items():
        cases[f"cross_{name}.md"] = markdown
    scale = runpy.run_path(str(experiments / "compare/scaling.py"))["cases"]()
    for name, (markdown, _) in scale.items():
        if name.startswith("scale_ticks_"):
            cases[f"{name}.md"] = markdown
    return cases


def verified(path: Path, digest: str) -> bytes:
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest().upper() != digest:
        raise ValueError(f"SHA-256 不匹配 {path}")
    return data


def documents(manifest: Path, corpus: Path) -> dict[str, bytes]:
    files = {}
    with manifest.open(encoding="utf-8", newline="") as stream:
        rows = csv.DictReader(stream, delimiter="\t")
        required = {"id", "bytes", "sha256", "stage", "error", "h1"}
        if not required.issubset(rows.fieldnames or ()):
            raise ValueError(f"清单缺少必要字段 {manifest}")
        for index, row in enumerate(rows, 1):
            if None in row or None in row.values():
                raise ValueError(f"清单第 {rows.line_num} 行的字段数量异常")
            key = row["id"]
            if not key.isdecimal() or int(key) != index:
                raise ValueError(f"清单编号异常 {key}")
            source = corpus / "inputs" / f"{key}.md"
            data = verified(source, row["sha256"])
            if len(data) != int(row["bytes"]):
                raise ValueError(f"字节数不匹配 {source}")
            if (row["stage"], row["error"]) == ("h1", "Destination"):
                continue
            if row["stage"] != "ok" or row["error"]:
                raise ValueError(f"清单状态异常 {key}")
            rendered = corpus / "current" / f"{key}.h1"
            files[f"real_forward.md/{key}.md"] = data
            files[f"real_reverse.html/{key}.html"] = verified(rendered, row["h1"])
    if not files:
        raise ValueError(f"清单缺少可用文档 {manifest}")
    return files


def experiments_dir() -> Path:
    return Path(__file__).resolve().parents[2]


def generate(output: Path, corpus: Path | None = None) -> list[Path]:
    if output.exists() and (not output.is_dir() or any(output.iterdir())):
        raise ValueError(f"需要新目录或空目录 {output}")
    experiments = experiments_dir()
    files = {name: text.encode("utf-8") for name, text in synthetic(experiments).items()}
    if corpus is not None:
        files.update(documents(experiments / "convert/research/documents.tsv", corpus))
    for parent in {(output / name).parent for name in files}:
        parent.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        with (output / name).open("xb") as stream:
            stream.write(data)
    return sorted(output.iterdir())


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path, help="新建目录或空目录")
    parser.add_argument("--corpus", type=Path, help="包含 inputs/ 和 current/ 的冻结语料目录")
    args = parser.parse_args()
    try:
        paths = generate(args.output, args.corpus)
    except (OSError, ValueError, csv.Error) as exc:
        parser.error(str(exc))
    for path in paths:
        print(path)
