import hashlib
import tempfile
import unittest
from pathlib import Path

import inputs


class InputTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)

    def test_synthetic_files_and_output_directory(self):
        paths = inputs.generate(self.root)
        self.assertEqual(paths, sorted(self.root.iterdir()))
        self.assertTrue(all(path.is_file() for path in paths))
        self.assertIn(self.root / "cross_plain.md", paths)
        with self.assertRaises(ValueError):
            inputs.generate(self.root)

        def read(name):
            return (self.root / f"import_{name}.html").read_bytes()

        direct = read("direct")
        self.assertNotIn(b"\r", direct)
        self.assertTrue(direct.endswith(b"\n"))
        self.assertEqual(read("direct_crlf"), direct.replace(b"\n", b"\r\n"))
        code = read("code_list")
        self.assertEqual(read("code_list_early"), code.replace(b"</code>", b"</CODE>", 1))
        head, close, tail = code.rpartition(b"</code>")
        self.assertEqual(read("code_list_late"), head + close.upper() + tail)
        for kind, tail, equivalent in (
            ("span", b"<p><span>tail</span></p>", b"<p>tail</p>"),
            ("unknown", b"<p>tail &nbsp;</p>", b"<p>tail \xc2\xa0</p>"),
        ):
            with self.subTest(kind=kind):
                self.assertEqual(read(f"late_{kind}"), read("direct_crlf") + tail)
                self.assertEqual(read(f"late_{kind}_lf"), direct + tail)
                self.assertEqual(read(f"early_{kind}_lf"), tail + b"\n" + direct[:-1])
                self.assertEqual(read(f"direct_{kind}_lf"), direct + equivalent)

    def test_markdown_controls_share_the_same_body(self):
        cases = inputs.markdown_cases()
        line = cases["simple_long_plain.md"]
        self.assertEqual(line.count("\n"), 1)
        self.assertEqual(cases["simple_long_heading.md"], "# " + line)
        self.assertEqual(cases["simple_long_list.md"], "- " + line)
        for count in (1, 512):
            first = cases[f"simple_early_{count}.md"]
            last = cases[f"simple_late_{count}.md"]
            heading, body = first.split("\n", 1)
            self.assertEqual(heading, "# late")
            self.assertEqual(last, body + heading + "\n")
            tagged = cases[f"simple_heading_tags_{count}.md"]
            self.assertEqual(cases[f"simple_early_list_{count}.md"], "- item\n\n" + tagged)
            self.assertEqual(cases[f"simple_late_list_{count}.md"], tagged + "- item\n\n")
            loose = "- item\n\n- next\n\n"
            self.assertEqual(cases[f"simple_early_loose_{count}.md"], loose + tagged)
            self.assertEqual(cases[f"simple_late_loose_{count}.md"], tagged + loose)

    def test_reference_controls_keep_uses_fixed(self):
        cases = inputs.markdown_cases()
        body, target = cases["ref_single.md"].split("\n\n", 1)
        self.assertEqual(target, "[k]: /route")
        self.assertEqual(cases["ref_late.md"], f"{body}\n\n_unhandled_\n\n{target}")
        self.assertEqual(cases["ref_fenced.md"], f"{body}\n\n~~~\n\n{target}")
        for width in (1, 8, 32, 256):
            first = cases[f"ref_first_{width}.md"].split("\n\n", 1)
            last = cases[f"ref_last_{width}.md"].split("\n\n", 1)
            self.assertEqual(first[0], body)
            self.assertEqual(last[0], body)
            self.assertEqual(len(first[1]), len(last[1]))
            self.assertEqual(first[1].splitlines(), [target] + last[1].splitlines()[:-1])
            self.assertEqual(last[1].splitlines()[-1], target)
            self.assertLess(max(len(first[1]), len(last[1])), 4096)

    def test_definition_window_and_output_cap_edges(self):
        cases = inputs.markdown_cases()
        for placement in ("first", "last"):
            source = cases[f"ref_duplicate_{placement}.md"]
            self.assertEqual(source[:-4096], "[][k]" * 1024)
            tail = source[-4096:]
            self.assertTrue(tail.startswith("\n\n"))
            self.assertEqual(tail.count("[a]: /"), 584)
            self.assertEqual(tail.count("[k]: /"), 1)
        for count in (3, 4):
            source = cases[f"ref_cap_{count}.md"]
            html = "<p>" + "a" * count + ('<a href="' + "&#x27;" * 14 + '"></a>') * 2 + "</p>\n"
            self.assertEqual(len(html) - 6 * len(source), 5 * (4 - count))

    def test_list_columns_and_quote_suffixes(self):
        cases = inputs.markdown_cases()
        for name, marker in (("dash", "- "), ("star", "*   "), ("plus", "+    ")):
            title, rest = cases[f"list_{name}.md"].splitlines()[:2]
            self.assertEqual(title, marker + "站点 *东门*")
            self.assertEqual(rest, " " * len(marker) + "行车时间")
            self.assertEqual(cases[f"list_{name}_loose.md"], cases[f"list_{name}.md"] + f"\n{marker}末班车\n")
        self.assertEqual(cases["list_escape_miss.md"], cases["list_escape.md"][:-1] + "_")
        self.assertEqual(cases["list_star_miss.md"], cases["list_star_loose.md"] + "    _")
        self.assertEqual(cases["list_star_first.md"], "*   末班车\n\n" + cases["list_star.md"])
        quotes = cases["guard_stray.md"].removesuffix("]:")
        self.assertEqual(len(quotes), 100002)
        self.assertEqual(cases["guard_incomplete.md"], quotes + "[x]:")
        self.assertEqual(cases["guard_definition.md"], quotes + "[x]: /a")

    def test_line_break_positions(self):
        cases = inputs.markdown_cases()
        for name in ("break", "inside", "literal", "outside"):
            block, body = cases[f"{name}_early.md"].split("\n\n", 1)
            self.assertEqual(block.count("<br>"), 1)
            self.assertNotIn("<br>", body)
            self.assertEqual(cases[f"{name}_late.md"], body + block + "\n\n")
        self.assertGreater(cases["break_dense.md"].count("<br>"), 1)
        for name in ("break_title", "break_table", "outside_middle"):
            before, after = cases[f"{name}.md"].split("<br>\n")
            self.assertGreaterEqual(len(after.encode()), len(before.encode()) + len("<br>\n"))

    def test_frozen_source_and_rendered_digests(self):
        def digest(data):
            return hashlib.sha256(data).hexdigest().upper()

        source = b"x\r\n"
        html = b"<p>x</p>\n"
        rejected = b"[x](Stream::map)"
        files = {
            self.root / "inputs/001.md": source,
            self.root / "current/001.h1": html,
            self.root / "inputs/002.md": rejected,
        }
        for path, data in files.items():
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(data)
        manifest = self.root / "documents.tsv"
        manifest.write_text(
            "id\tbytes\tsha256\tstage\terror\th1\n"
            f"001\t{len(source)}\t{digest(source)}\tok\t\t{digest(html)}\n"
            f"002\t{len(rejected)}\t{digest(rejected)}\th1\tDestination\t-\n",
            encoding="utf-8",
        )
        expected = {"real_forward.md/001.md": source, "real_reverse.html/001.html": html}
        self.assertEqual(inputs.documents(manifest, self.root), expected)
        for path, data in files.items():
            with self.subTest(file=path.name):
                path.write_bytes(b"!" + data[1:])
                try:
                    with self.assertRaisesRegex(ValueError, "SHA-256"):
                        inputs.documents(manifest, self.root)
                finally:
                    path.write_bytes(data)


if __name__ == "__main__":
    unittest.main()
