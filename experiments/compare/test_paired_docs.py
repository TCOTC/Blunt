import csv
import json
import sys
import tempfile
import unittest
from contextlib import nullcontext
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

with patch.dict(sys.modules, machine=SimpleNamespace()):
    import adapter
    import bench
    import document_audit
    import paired_docs
    import recover

BASE = b'<p><a href="http://[::1]">x</a></p>\n'
TABLE = b"<table><thead><tr><th>a</th></tr></thead></table>\n"


def reply(engine, path):
    key = path.stem.removeprefix("doc_")
    error = "Destination" if key == "006" and engine == "blunt" else ""
    html = TABLE if key == "003" else BASE
    if engine != "blunt" and key == "002" and engine != "md4c":
        html = b"<p>different</p>"
    if engine == "md4c":
        if key == "003":
            html = TABLE.replace(b"><", b">\n<")
        if key == "004":
            html = BASE.replace(b"[::1]", b"%5B::1%5D")
        if key == "005":
            html = b"<p><kbd><em></kbd> x </em></p>"
    return nullcontext(SimpleNamespace(html=html, error=error))


class PairedDocs(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        history = []
        for i in range(1, 7):
            key = f"{i:03d}"
            source = (key + "\r\n").encode()
            (self.root / f"{key}.md").write_bytes(source)
            h1 = recover.digest(TABLE if i == 3 else BASE)
            history.append(dict(id=key, path=f"docs/{key}.md", bytes=str(len(source)), sha256=recover.digest(source),
                                h1="-" if i == 6 else h1, error="Destination" if i == 6 else ""))
        self.enterContext(patch.object(recover, "records", return_value=(history, b"")))
        self.enterContext(patch.object(document_audit, "build", return_value={}))
        self.enterContext(patch.object(adapter, "start", side_effect=reply))
        self.enterContext(patch.object(bench, "build_id", side_effect=lambda engines: dict(engines=engines)))
        self.audit = self.root / "audit"
        self.run_folder = self.root / "pair"
        self.assertEqual(document_audit.audit(self.audit, self.root), 0)
        self.docs, self.digest = paired_docs.coverage(self.audit)

    def prepare(self, peer="md4c"):
        paired_docs.prepare(self.run_folder, self.root, self.docs, self.digest, peer)

    def test_disjoint_groups_and_replay(self):
        inventory = paired_docs.inventory(self.docs)
        self.assertEqual(inventory["shared"]["ids"], ["001"])
        labels = inventory["by_peer"]["md4c"]
        self.assertEqual({k: v["ids"] for k, v in labels.items()}, {
            "additional": ["002"], "equivalent": ["003"],
            "different": ["004"], "unclassified": ["005"], "policy": ["006"],
        })
        self.prepare()
        replay = json.loads((self.run_folder / "replay.json").read_text(encoding="utf-8"))
        self.assertEqual(replay["ids"], ["001", "002"])
        self.assertEqual((self.run_folder / "inputs/doc_001.md").read_bytes(), b"001\r\n")
        self.assertEqual((self.run_folder / "inputs/doc_001.html").read_bytes(), BASE)
        with (self.run_folder / "checks.csv").open(encoding="utf-8") as file:
            rows = list(csv.DictReader(file))
        self.assertEqual([(r["case"], r["engine"]) for r in rows],
                         [(k, e) for k in ("doc_001", "doc_002") for e in ("blunt", "md4c")])

    def test_all_uses_full_intersection(self):
        self.prepare("all")
        replay = json.loads((self.run_folder / "replay.json").read_text(encoding="utf-8"))
        self.assertEqual(replay["ids"], ["001"])
        self.assertEqual(replay["engines"], list(adapter.ENGINES))
        self.assertEqual((self.run_folder / "inputs/doc_001.html").read_bytes(), BASE)
        build = dict(engines=replay["engines"], rounds=2, checks=replay["checks"], core=1)
        keys = list(bench.schedule(self.run_folder, build))
        self.assertEqual(keys, [(i, "doc_001", e) for i in range(2)
                                for e in (adapter.ENGINES if i == 0 else reversed(adapter.ENGINES))])
        (self.run_folder / "build.json").write_text(json.dumps(build), encoding="utf-8")
        rows = [dict(case="doc_001", engine=e, round_ns=(100, 110)) for e in adapter.ENGINES]
        with patch.object(paired_docs.report, "summary", return_value=rows):
            ratios = paired_docs.review(self.run_folder, self.docs, self.digest, "all")
            self.assertEqual(list(ratios["001"]), list(adapter.ENGINES[1:]))

    def test_output_drift(self):
        bad = nullcontext(SimpleNamespace(html=b"changed", error=""))
        with patch.object(adapter, "start", return_value=bad), self.assertRaises(ValueError):
            self.prepare("all")
        self.assertFalse((self.run_folder / "checks.csv").exists())
        self.assertFalse((self.run_folder / "inputs/doc_001.html").exists())

    def test_drift_on_selected_document(self):
        (self.root / "002.md").write_bytes(b"002\n")
        with self.assertRaises(ValueError):
            self.prepare()
        self.assertFalse((self.run_folder / "checks.csv").exists())

    def test_review_requires_the_replayed_pair(self):
        self.prepare()
        engines = ["blunt", "md4c"]
        config = dict(engines=engines, checks=adapter.digest((self.run_folder / "checks.csv").read_bytes()),
                      rounds=2, core=1)
        (self.run_folder / "build.json").write_text(json.dumps(config), encoding="utf-8")
        rows = [dict(case=name, engine=engine, round_ns=times)
                for name in ("doc_001", "doc_002")
                for engine, times in zip(engines, ((100, 110), (200, 210)))]
        with patch.object(paired_docs.report, "summary", return_value=rows):
            ratios = paired_docs.review(self.run_folder, self.docs, self.digest, "md4c")
            self.assertEqual(set(ratios), {"001", "002"})
            self.assertEqual(ratios["001"]["md4c"]["round1"], 0.5)
            with self.assertRaises(ValueError):
                paired_docs.review(self.run_folder, self.docs, self.digest, "pulldown")

            args = self.run_folder, self.docs, self.digest, "md4c"
            inputs = self.run_folder / "inputs"
            self.assertEqual(paired_docs.review(*args, verify_files=True), ratios)
            for ext, changed in (("md", b"020\r\n"), ("html", BASE.replace(b">x<", b">y<"))):
                path = inputs / f"doc_002.{ext}"
                original = path.read_bytes()
                self.assertEqual(len(changed), len(original))
                path.write_bytes(changed)
                with self.subTest(ext=ext), self.assertRaisesRegex(ValueError, "replay file mismatch"):
                    paired_docs.review(*args, verify_files=True)
                path.write_bytes(original)
            inputs.rename(self.root / "saved")
            self.assertEqual(paired_docs.review(*args), ratios)
            with self.assertRaisesRegex(ValueError, "replay file unavailable"):
                paired_docs.review(*args, verify_files=True)

    def test_mislabel(self):
        path = self.audit / "coverage.csv"
        data = path.read_bytes().replace(b",equivalent,", b",exact,")
        path.write_bytes(data)
        summary = self.audit / "summary.json"
        record = json.loads(summary.read_text(encoding="utf-8"))
        record["coverage_sha256"] = adapter.digest(data)
        summary.write_text(json.dumps(record), encoding="utf-8")
        with self.assertRaises(ValueError):
            paired_docs.coverage(self.audit)


if __name__ == "__main__":
    unittest.main()
