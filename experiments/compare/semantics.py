"""Strict signatures for the Markdown renderers' controlled HTML fragments."""

import re
from html.entities import html5

SPACE = " \t\r\n\f"
BLOCK = set("p h1 h2 h3 h4 h5 h6 ul ol blockquote hr pre table".split())
INLINE = set("a img br code em strong del s b i u ins sub sup mark kbd samp var span".split())
VOID = {"br", "img", "hr"}
STRUCTURE = {
    "": BLOCK, "blockquote": BLOCK, "ul": {"li"}, "ol": {"li"},
    "table": {"thead", "tbody"}, "thead": {"tr"}, "tbody": {"tr"}, "tr": {"th", "td"},
}
CHILDREN = {**STRUCTURE, "li": BLOCK | INLINE, "pre": {"code"}, "code": set()}
ATTRS = set("href src alt title class id start align style".split())
TAG = re.compile(r"<(/?)([a-z][a-z0-9]*)")
ATTR = re.compile(r"""[ \t\r\n\f]+([a-z][a-z0-9-]*)[ \t]*=[ \t]*("[^"<]*"|'[^'<]*')""")
END = re.compile(r"[ \t\r\n\f]*(/?)>")
ENTITY = re.compile(r"&(#(?:[xX][0-9a-fA-F]+|[0-9]+)|[A-Za-z][A-Za-z0-9]*);|&(?=[#A-Za-z0-9])")


def _entity(match):
    name = match[1]
    if name and name.startswith("#"):
        number = name[1:]
        n = int(number[1:], 16) if number[0] in "xX" else int(number)
        if n in (9, 10) or 32 <= n <= 0x10FFFF and not (127 <= n <= 159 or 0xD800 <= n <= 0xDFFF):
            return chr(n)
    elif name and name + ";" in html5:
        return html5[name + ";"]
    raise ValueError("unsupported character reference")


def signature(html: bytes) -> tuple:
    text = html.decode("utf-8")
    if "\0" in text:
        raise ValueError("null character")
    stack = [""]
    out = []
    pos = 0
    anchor = False
    while pos < len(text):
        parent = stack[-1]
        if text[pos] != "<":
            end = text.find("<", pos)
            end = len(text) if end < 0 else end
            data = ENTITY.sub(_entity, text[pos:end])
            pos = end
            if parent in STRUCTURE:
                if data.strip(SPACE):
                    raise ValueError("text outside a text container")
                continue
            if parent == "li" and not data.strip(SPACE):
                following = TAG.match(text, pos)
                left = out[-1][0].lstrip("/")
                right = following[2] if following else ""
                if left in BLOCK and right in BLOCK | {"li"} or left == "li" and right in BLOCK:
                    continue
            out.append(("#", data))
            continue

        tag = TAG.match(text, pos)
        if not tag:
            raise ValueError(f"unknown markup at {pos}")
        closing, name = tag.groups()
        pos = tag.end()
        attrs = {}
        while attr := ATTR.match(text, pos):
            key, value = attr.groups()
            if key in attrs or key not in ATTRS:
                raise ValueError(f"duplicate or unknown attribute {key}")
            attrs[key] = ENTITY.sub(_entity, value[1:-1])
            pos = attr.end()
        end = END.match(text, pos)
        if not end or end[1] and (closing or name not in VOID):
            raise ValueError(f"invalid tag {name}")
        pos = end.end()
        if closing:
            if name != parent or attrs:
                raise ValueError(f"unexpected end tag {name}")
            if name in ("table", "thead", "tr") and out[-1][0] == name:
                raise ValueError(f"empty {name}")
            stack.pop()
            if name == "a":
                anchor = False
        else:
            if name not in CHILDREN.get(parent, INLINE):
                raise ValueError(f"unexpected {name} inside {parent}")
            if parent == "table" and out[-1][0] != ("table" if name == "thead" else "/thead"):
                raise ValueError("unexpected table section")
            if name == "a":
                if anchor or "href" not in attrs:
                    raise ValueError("nested or incomplete link")
                anchor = True
            if name == "img" and "src" not in attrs:
                raise ValueError("missing image source")
            if name not in VOID:
                stack.append(name)
        out.append((closing + name, tuple(sorted(attrs.items()))))
    if len(stack) != 1:
        raise ValueError(f"unclosed {stack[-1]}")
    return tuple(out)
