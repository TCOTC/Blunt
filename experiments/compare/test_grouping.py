import sys
import tempfile
import unittest
from pathlib import Path
from shutil import copyfile
from types import SimpleNamespace
from unittest.mock import patch

with patch.dict(sys.modules, machine=SimpleNamespace()), patch.object(sys, "path", sys.path.copy()):
    import grouping
    from grouping import adapter, load, paired_docs, trace


SESSION = adapter.HERE / "results/pulldown"
COVERAGE = adapter.HERE / "results/coverage"


class GroupingTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))

    def test_archived_pair(self):
        with patch.object(trace, "source", side_effect=AssertionError("unexpected Git access")):
            result = grouping.grouping(SESSION, expect=SESSION / "grouping.json")
        self.assertEqual(result["identity"]["excluded"], 38)
        self.assertEqual(result["groups"]["direct"]["lower"], 12)
        self.assertEqual(result["documents"]["045"]["direction"], "reversal")
        self.assertEqual(result["origins"]["markdown-it"],
                         dict(documents=16, bytes=51115, lower=1, higher=7, overlap=7, reversal=1))
        with self.assertRaisesRegex(ValueError, "complete local trace"):
            grouping.grouping(SESSION, grouping.INLINE)
        for name in ("build.json", "replay.json"):
            copyfile(SESSION / name, self.root / name)
        with self.assertRaisesRegex(ValueError, "replay file"):
            grouping.grouping(self.root, verify_files=True)

    def test_changed_group_totals(self):
        expected = load(SESSION / "grouping.json")
        expected["origins"]["markdown-it"]["higher"] -= 1
        expected["origins"]["markdown-it"]["lower"] += 1
        path = self.root / "grouping.json"
        path.write_bytes(trace.encoded(expected))
        with self.assertRaisesRegex(ValueError, "grouping differs"):
            grouping.grouping(SESSION, expect=path)

    def test_swapped_labels_with_matching_totals_and_digest(self):
        for a, b in ((b"016,commonmark-spec,", b"061,vercel-streamdown,"),
                     (b"001,blunt,common,", b"002,blunt,additional,")):
            with self.subTest(row=a):
                raw = (COVERAGE / "coverage.csv").read_bytes()
                for key in (a, b):
                    self.assertEqual(raw.count(key), len(adapter.ENGINES))
                raw = raw.replace(a, a[:4] + b[4:]).replace(b, b[:4] + a[4:])
                (self.root / "coverage.csv").write_bytes(raw)
                summary = load(COVERAGE / "summary.json")
                summary["coverage_sha256"] = adapter.digest(raw)
                (self.root / "summary.json").write_bytes(trace.encoded(summary))
                with self.assertRaisesRegex(ValueError, "blunt: missing or inconsistent coverage"):
                    paired_docs.coverage(self.root)

    def test_changed_trace(self):
        docs, _ = paired_docs.coverage(COVERAGE)
        source = load(SESSION / "source.json")
        for name in ("documents.tsv", "passes.tsv", "receipt.json"):
            copyfile(grouping.INLINE / name, self.root / name)
        path = self.root / "summary.json"
        copyfile(grouping.INLINE / "prior.json", path)
        with self.assertRaisesRegex(ValueError, "trace revision"):
            grouping.observations(self.root, source, docs, full=False)
        for section, key, reason in (("source", "src/lib.rs", "converter differs"),
                                     ("files", "cases/061.md", "trace cases"),
                                     ("files", "cases/061.h1", "trace cases"),
                                     ("files", "cases/050.h1", "trace cases")):
            with self.subTest(key=key):
                receipt = load(grouping.INLINE / "receipt.json")
                receipt[section][key] = "0" * 64
                (self.root / "receipt.json").write_bytes(trace.encoded(receipt))
                summary = load(grouping.INLINE / "summary.json")
                summary["source"] = trace.sha(trace.encoded(receipt["source"]))
                summary["receipt"] = trace.sha(trace.encoded(receipt))
                path.write_bytes(trace.encoded(summary))
                with self.assertRaisesRegex(ValueError, reason):
                    grouping.observations(self.root, source, docs, full=False)
        copyfile(grouping.INLINE / "receipt.json", self.root / "receipt.json")
        copyfile(grouping.INLINE / "summary.json", path)
        (self.root / "passes.tsv").write_bytes(b"")
        with self.assertRaisesRegex(ValueError, "trace tables"):
            grouping.observations(self.root, source, docs, full=False)
