FIELDS = "document heading quote list item code_block rule emph strong link image code table strike".split()


def signature(**counts: int) -> str:
    if counts.keys() - set(FIELDS) or any(n < 0 for n in counts.values()):
        raise ValueError(counts)
    values = {"document": 1, **counts}
    return " ".join(str(values.get(field, 0)) for field in FIELDS)


EXPECTED = {
    "short": signature(code=1, link=1),
    "plain": signature(),
    "bilingual": signature(),
    "inline_tags": signature(strong=256, link=256),
    "references": signature(link=512, code=256),
    "headings": signature(heading=128),
    "links": signature(link=1024),
    "inline_code": signature(code=1536),
    "lists_quotes": signature(quote=320, list=320, item=960),
    "mixed": signature(
        heading=256, quote=256, list=256, item=512, code_block=256,
        emph=256, strong=256, link=256, code=256,
    ),
    "doc_001": signature(heading=4, list=2, item=6, link=1, code=7),
    "doc_004": signature(heading=5, list=2, item=10, link=6, code=20),
    "doc_005": signature(heading=2, list=2, item=8),
    "doc_033": signature(heading=3, list=1, item=2, link=3, code=1),
}


def probes(extensions: bool) -> dict[str, tuple[str, str]]:
    return {
        "empty": ("", signature()),
        "literal": ("`**x** [a](b) *x* ~~s~~`\r\n", signature(code=1)),
        "containers": (
            "# A\n\n> *注意*\n\n1. **B**\n2. [C](u) ![D](v)\n\n"
            "---\n\n```text\n# E\n```\n",
            signature(
                heading=1, quote=1, list=1, item=2, code_block=1, rule=1,
                emph=1, strong=1, link=1, image=1,
            ),
        ),
        "extensions": (
            "| a | b |\n| --- | --- |\n| 1 | ~~2~~ |\n",
            signature(table=1, strike=1) if extensions else signature(),
        ),
    }
