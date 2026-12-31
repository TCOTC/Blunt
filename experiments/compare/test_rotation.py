import json
import sys
import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from shutil import copyfile
from types import SimpleNamespace
from unittest.mock import patch

with patch.dict(sys.modules, machine=SimpleNamespace()):
    import adapter
    import compare_builds
    import rotation
    from browser.audit import load
    from turns import SIDES, check_turns


def save(path, value):
    path.write_bytes(json.dumps(value, separators=(",", ":")).encode() + b"\n")


def replace_samples(root, edit):
    path = root / "before/samples.jsonl"
    rows = [json.loads(raw) for raw in path.read_bytes().splitlines()]
    edit(rows)
    data = [json.dumps(row, separators=(",", ":")).encode() + b"\n" for row in rows]
    path.write_bytes(b"".join(data))
    log = root / "turns.jsonl"
    turns = [json.loads(raw) for raw in log.read_bytes().splitlines()]
    for turn in turns:
        for edge in ("before", "after"):
            ref = turn[edge]["before"]
            ref["sha256"] = adapter.digest(b"".join(data[:ref["rows"]]))
    log.write_bytes(b"".join(json.dumps(turn).encode() + b"\n" for turn in turns))


class RotationTests(unittest.TestCase):
    def copy(self):
        root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        for name in ("alternate.py", "driver.json", "turns.jsonl"):
            copyfile(rotation.ARCHIVE / name, root / name)
        for side in SIDES:
            (root / side).mkdir()
            for name in ("source.json", "build.json", "samples.jsonl", "checks.csv"):
                copyfile(rotation.ARCHIVE / side / name, root / side / name)
        return root

    def test_archived_rotation(self):
        result = rotation.review(rotation.ARCHIVE)
        self.assertEqual(result["plan"]["compare"], "e9aa01d66440a0229e7508a6cba662dd7e74a4c07bebc5a03996888d843fc5a9")
        self.assertEqual(result["turns_sha256"], "f894725ae62a2953d3775d8dbf06dfd59741de7d49d2a942e27a400969fb43f3")
        self.assertEqual(result["before"]["source_sha256"],
                         "3419e2a5906928976b750c4da5c49cad8b78aef2286ca1311cbaf205f9d4d2cc")
        self.assertEqual(result["after"]["source_sha256"],
                         "da67759ecad958ef4322d934b589503a082f3561b04ed5eb11380846b5defd9c")
        self.assertEqual([(result[s]["accepted"], result[s]["excluded"]) for s in SIDES], [(144, 6), (144, 4)])
        self.assertEqual(result["builds"]["controls"], ["md4c"])
        root = rotation.ARCHIVE.parent
        docs, sha = rotation.paired_docs.coverage(root / "coverage")
        for side, archive in zip(SIDES, ("containers", "references"), strict=True):
            folder = root / archive
            manifest = folder / "source.json"
            self.assertEqual(adapter.digest(manifest.read_bytes()), result[side]["source_sha256"])
            source = load(manifest)
            finished = datetime.fromisoformat(source["finished_at"])
            traces = ("trace64", "trace256") if archive == "references" else ()
            for group in ("html", "documents", "browser", *traces):
                rotation.provenance.check_run(folder / group, source["artifacts"], finished)
            rotation.paired_docs.review(folder / "documents", docs, sha, "all")
        blunt = result["cases"]["doc_062"]["blunt"]
        self.assertAlmostEqual(blunt["ratio"], 0.28220418)
        self.assertEqual(blunt["after"]["single_p95_ns"], 10875)
        self.assertEqual(blunt["after"]["private_bytes"], 1875968)
        self.assertEqual(blunt["after"]["peak_working_set"], 9891840)
        folder = rotation.ARCHIVE / "before"
        with self.assertRaisesRegex(ValueError, "round count"):
            compare_builds.archive(folder, load(folder / "build.json"))

    def test_interrupted_retry(self):
        root = self.copy()
        log = root / "turns.jsonl"
        prefix = log.read_bytes().splitlines(keepends=True)[:4]
        log.write_bytes(b"".join(prefix))
        boundary = json.loads(prefix[-1])["after"]
        for side in SIDES:
            path = root / side / "samples.jsonl"
            rows = path.read_bytes().splitlines(keepends=True)
            path.write_bytes(b"".join(rows[:boundary[side]["rows"]]))
        ready = datetime(2026, 12, 31, tzinfo=timezone.utc)
        self.assertEqual(check_turns(root, 6, 24, ready, complete=False), (1, "before", 1))
        with self.assertRaisesRegex(ValueError, "unfinished rotation"):
            rotation.review(root)

    def test_wrong_global_order_with_matching_hashes(self):
        def reorder(rows):
            times = [r["utc"] for r in rows]
            rows.insert(0, rows.pop(3))
            for row, timestamp in zip(rows, times, strict=True):
                row["utc"] = timestamp

        root = self.copy()
        replace_samples(root, reorder)
        with self.assertRaisesRegex(ValueError, "global sample order"):
            rotation.review(root)

    def test_contradictory_samples_with_matching_hashes(self):
        for edit, reason in [
            (dict(valid=False), "expected round|attempt limit"),
            (dict(utc="2030-01-01T00:00:00+00:00"), "sample time"),
            (dict(wall_ns=1000), "process time"),
            (dict(private_bytes=-1), "sample counters"),
            (dict(core=0), "inconsistent session"),
        ]:
            with self.subTest(edit=edit):
                root = self.copy()
                replace_samples(root, lambda rows: rows[0].update(edit))
                with self.assertRaisesRegex(ValueError, reason):
                    rotation.review(root)

    def test_wrong_receipt_and_time(self):
        root = self.copy()
        path = root / "before/source.json"
        source = load(path)
        copyfile(root / "after/source.json", path)
        with self.assertRaisesRegex(ValueError, "Rust executable"):
            rotation.review(root)
        source.pop("checksum")
        source["finished_at"] = "2026-12-31T11:54:05.900000+00:00"
        save(path, dict(source, checksum=adapter.digest(rotation.provenance.stamp(source))))
        with self.assertRaisesRegex(ValueError, "time order"):
            rotation.review(root)

    def test_archive_mismatch(self):
        root = self.copy()
        build = root / "after/build.json"
        config = load(build)
        config["files"]["md4c.exe"] = "d" * 64
        log = (root / "turns.jsonl").read_bytes().splitlines(keepends=True)
        altered = json.loads(log[0])
        altered["after"]["after"]["rows"] = 1
        inactive = json.dumps(altered).encode() + b"\n" + b"".join(log[1:])
        rows = (root / "after/samples.jsonl").read_bytes().splitlines(keepends=True)
        for name, data, reason in [
            ("alternate.py", b"different", "plan changed"),
            ("turns.jsonl", inactive, "after prefix"),
            ("turns.jsonl", b"".join(log[1:]), "expected round"),
            ("after/samples.jsonl", b"".join(rows[:-1]), "missing row"),
            ("after/build.json", json.dumps(config).encode(), "identical MD4C"),
            ("after/checks.csv", b"different", "session checks"),
            ("turns.jsonl", (root / "turns.jsonl").read_bytes()[:-1], "unfinished line"),
            ("before/samples.jsonl", (root / "before/samples.jsonl").read_bytes()[:-1], "unfinished line"),
            ("after/samples.jsonl", (root / "after/samples.jsonl").read_bytes() + b"{}\n", "unlogged"),
        ]:
            path = root / name
            original = path.read_bytes()
            path.write_bytes(data)
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, reason):
                rotation.review(root)
            path.write_bytes(original)
        with self.assertRaisesRegex(ValueError, "replay file unavailable"):
            rotation.review(root, verify_files=True)

    def test_conflicting_signals(self):
        result = rotation.change([100] * 6, [70, 120] * 3)
        self.assertEqual((result["ab_ratio"], result["ba_ratio"], result["direction"]), (0.7, 1.2, "overlap"))
        self.assertEqual(rotation.change([100] * 6, [50, 50, 80, 110, 130, 130])["omit_one_range"], [0.8, 1.1])
        self.assertEqual(rotation.change([10] * 3 + [100] * 3, [11, 11, 11, 101, 1, 1])["ratio"], 0.2)


if __name__ == "__main__":
    unittest.main()
