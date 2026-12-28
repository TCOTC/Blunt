import json
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

here = Path(__file__).resolve().parent
lab = here.parents[2] / ".tmp/inline-lab"
sys.path.insert(0, str(lab / "python"))

import markdown
import markdown2
import mistune

samples = {
    "inner": "<kbd>**Ctrl**</kbd>",
    "inner-html": "<kbd><strong>Ctrl</strong></kbd>",
    "double": "<kbd>**</kbd>",
    "outer": "**<kbd>Ctrl</kbd>**",
    "mixed": "<kbd>**Ctrl** + *C*</kbd>",
    "partial": "<kbd>Ctrl + **C**</kbd>",
    "inner-escape": r"<kbd>\*\*Ctrl\*\*</kbd>",
    "outer-cjk": "前**<kbd>Ctrl</kbd>**后",
    "nested": "<kbd><kbd>Ctrl</kbd> + <kbd>**C**</kbd></kbd>",
    "sup": "<sup>*x*</sup>",
    "sub": "<sub>**i**</sub>",
    "tags": " ".join(f"<{tag}>**x**</{tag}>" for tag in ["u", "ins", "mark", "samp", "var"]),
    "html-code": "<code>**Ctrl**</code>",
    "code": "`<kbd>**Ctrl**</kbd>`",
    "inner-code": "<kbd>`**Ctrl**`</kbd>",
    "inner-link": "<kbd>[Ctrl](/x)</kbd>",
    "outer-link": "[<kbd>Ctrl</kbd>](/x)",
    "outer-siblings": "**<kbd>Ctrl</kbd> + <kbd>C</kbd>**",
    "reference": "<sup>[1]</sup>\n\n[1]: /x",
    "alt": "![<kbd>Ctrl</kbd>](/x)",
    "inner-auto": "[左 <https://example.org> 右](/doc)",
    "stars": "<kbd>*</kbd> 或 <kbd>*</kbd>",
    "sup-stars": "<sup>*</sup> 或 <sup>*</sup>",
    "sup-ticks": "<sup>`</sup> 和 <sup>`</sup>",
    "sup-brackets": "<sup>[</sup> 和 <sup>](url)</sup>",
    "ticks": "<kbd>`</kbd> 和 <kbd>`</kbd>",
    "brackets": "<kbd>[</kbd> 和 <kbd>](url)</kbd>",
    "cross-out": "<kbd>**Ctrl</kbd>**",
    "cross-in": "**<kbd>Ctrl**</kbd>",
    "dangling": "<kbd>**Ctrl**",
    "multiline": "<kbd>\n**Ctrl**\n</kbd>",
    "div": "<div>\n**Ctrl**\n</div>",
}


def call(args, source):
    return subprocess.run(
        args, cwd=lab, input=source, stdout=subprocess.PIPE, check=True,
        encoding="utf-8",
    ).stdout


def probe():
    inputs = list(samples.values())
    payload = json.dumps(inputs, ensure_ascii=False)
    outputs = json.loads(call(["node", "engines.mjs"], payload))
    outputs.update(json.loads(call(["node", "engines.ruby.mjs"], payload)))
    for name, render in {
        "python-markdown": markdown.markdown,
        "markdown2": markdown2.markdown,
        "mistune": mistune.create_markdown(),
        "mistune-html": mistune.create_markdown(escape=False),
    }.items():
        outputs[name] = list(map(render, inputs))

    cmark = lab.parent / "cmark-build/src/cmark.exe"
    pandoc = lab / "python/pypandoc/files/pandoc.exe"
    commands = {
        "cmark": [cmark],
        "cmark-html": [cmark, "--unsafe"],
        "pandoc": [pandoc, "-f", "markdown", "-t", "html5", "--wrap=none"],
        "pandoc-commonmark": [pandoc, "-f", "commonmark", "-t", "html5", "--wrap=none"],
    }
    for mode in ("goldmark", "goldmark-html", "lute", "protyle", "textmark"):
        commands[mode] = [lab / "engines.exe", mode]
    for mode in ("pulldown", "markdown-rs", "markdown-rs-html"):
        commands[mode] = [lab / "target/debug/engines.exe", mode]
    for name, args in commands.items():
        outputs[name] = [call(args, source) for source in inputs]
    for index, (case, source) in enumerate(samples.items()):
        groups = defaultdict(list)
        for name, results in outputs.items():
            groups[results[index].strip()].append(name)
        yield {"case": case, "source": source, "html": groups}


if __name__ == "__main__":
    path = lab / "outputs.jsonl"
    with path.open("w", encoding="utf-8", newline="\n") as out:
        for result in probe():
            print(json.dumps(result, ensure_ascii=False), file=out)
    if path.read_text(encoding="utf-8") != (here / path.name).read_text(encoding="utf-8"):
        raise SystemExit(f"输出有变化，请核对 {path}")
    print(f"已核对 {len(samples)} 组行内 HTML 输入")
