import unittest

from semantics import signature


def sig(fragment):
    return signature(fragment.encode("utf-8"))


class Semantics(unittest.TestCase):
    def test_block_formatting(self):
        for a, b in [
            ("<p>甲</p>\n<hr />\n<p>乙</p>\n", "<p>甲</p><hr><p>乙</p>"),
            ("<ul>\n<li>甲</li>\n<li>乙</li>\n</ul>", "<ul><li>甲</li><li>乙</li></ul>"),
            ("<li>\n<p>x</p>\n<p>y</p>\n</li>", "<li><p>x</p><p>y</p></li>"),
        ]:
            if a.startswith("<li>"):
                a, b = f"<ol>{a}</ol>", f"<ol>{b}</ol>"
            self.assertEqual(sig(a), sig(b))
        table = "<table><thead><tr><th>x</th></tr></thead><tbody><tr><td>y</td></tr></tbody></table>"
        self.assertEqual(sig(table), sig(table.replace("><", ">\n  <")))

    def test_character_references_and_void_tags(self):
        self.assertEqual(
            sig('<p><a href="/?a&amp;b" title="&quot;">&#30002;</a><br/><img src="/i" alt="x"/></p>'),
            sig("""<p><a title='"' href='/?a&#38;b'>&#x7532;</a><br><img alt='x' src='/i'></p>"""),
        )
        self.assertNotEqual(sig("<p>&amp;lt;</p>"), sig("<p>&lt;</p>"))

    def test_content_and_structure_stay_distinct(self):
        for a, b in [
            ("<p>a b</p>", "<p>a\nb</p>"),
            ("<p>a<br> b</p>", "<p>a<br>\nb</p>"),
            ("<p>a&nbsp;b</p>", "<p>a b</p>"),
            ("<p><s>x</s></p>", "<p><del>x</del></p>"),
            ("<p><em>x</em> <em>y</em></p>", "<p><em>x</em><em>y</em></p>"),
            ("<ol><li> </li></ol>", "<ol><li></li></ol>"),
            ("<ul><li>a</li></ul>", "<ul><li><p>a</p></li></ul>"),
            ("<pre><code>x\n</code></pre>", "<pre><code>x</code></pre>"),
            ('<p><a href="/x">x</a></p>', '<p><a href="/%78">x</a></p>'),
            ('<p><img src="x" alt="a"></p>', '<p><img src="x" alt="b"></p>'),
        ]:
            self.assertNotEqual(sig(a), sig(b), a)

    def test_ambiguous_or_invalid_markup(self):
        for html in [
            "ERR render", "<p>", "<p>x</p><", "<p>x</p>tail", "<p><em></p></em>",
            "<script>x</script>", "<!--unknown-->", "<p/>", "<p><br></br></p>",
            "<p>&bad;</p>", "<p>&amp</p>", "<p>&#0;</p>", "<p>&#xD800;</p>",
            '<p><a href="x" href="y">x</a></p>', '<p><img src="x></p>',
            '<p><a href="x"><em><a href="y">x</a></em></a></p>',
            "<ul><li>x</ul>", "<table><tr><td>x</td></tr></table>",
            "<table>text</table>", "<pre><code> x </pre></code>",
        ]:
            with self.assertRaises(ValueError, msg=html):
                sig(html)
        with self.assertRaises(ValueError):
            signature(b"<p>\xff</p>")


if __name__ == "__main__":
    unittest.main()
