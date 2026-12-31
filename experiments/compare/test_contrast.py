import csv
import json
import sys
import unittest
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

import corpus
import scaling
from adapter import RUST, digest

with patch.dict(sys.modules, machine=SimpleNamespace()):
    import bench
    import compare_builds
    import contrast
    import paired_docs
    import provenance
    import real


FOLDER = Path("synthetic")


def sample(times, case="plain", size=100, group="common"):
    return [
        {"case": case, "group": group, "bytes": size, "engine": e, "rounds": 2, "round_ns": pair}
        for e, pair in times.items()
    ]


def analyze(rows, scale=False):
    with patch.object(contrast.report, "summary", return_value=rows) as summary:
        result = contrast.analyze(FOLDER, scale=scale)
    summary.assert_called_once_with(FOLDER, 2, allow_partial=False, include_rounds=True)
    return result


class ContrastTests(unittest.TestCase):
    def test_archived_summaries(self):
        for mode in ("html", "parse", "scale", "optimized", "documents", "containers/documents",
                     "containers/html", "references/documents", "references/html", "pulldown"):
            folder = Path(__file__).parent / "results" / mode
            tables = {"timing": contrast.report.summary(folder, 2), "contrast": contrast.analyze(folder)}
            if mode == "scale":
                tables["growth"] = contrast.analyze(folder, scale=True)
            for name, rows in tables.items():
                with self.subTest(mode=mode, table=name):
                    with (folder / f"{name}.csv").open(encoding="utf-8-sig", newline="") as file:
                        expected = list(csv.DictReader(file))
                    self.assertEqual(expected, [{k: str(v) for k, v in row.items()} for row in rows])

    def test_release_cohorts(self):
        root = Path(__file__).parent / "results"
        optimized, documents = root / "optimized", root / "documents"
        record = provenance.load(root / "source.json")
        checksum = record.pop("checksum")
        self.assertEqual(checksum, digest(provenance.stamp(record)))
        finished = datetime.fromisoformat(record["finished_at"])
        for folder in (optimized, documents):
            provenance.check_run(folder, record["artifacts"], finished)

        change = compare_builds.compare(root / "html", optimized)
        self.assertEqual(change, json.loads((root / "change.json").read_text(encoding="utf-8")))
        self.assertIn(RUST.name, change["changed_files"])
        self.assertTrue({"blunt", "pulldown", "comrak"} <= set(change["changed_engines"]))
        self.assertTrue(set(change["controls"]).isdisjoint(change["changed_engines"]))

        docs, fingerprint = paired_docs.coverage(root / "coverage")
        ratios = paired_docs.review(documents, docs, fingerprint, "all")
        config = json.loads((documents / "build.json").read_text(encoding="utf-8"))
        current = json.loads((optimized / "build.json").read_text(encoding="utf-8"))
        self.assertEqual(config, dict(current, checks=config["checks"]))
        shared, _ = compare_builds.archive(documents, config)
        self.assertEqual(list(shared), [f"doc_{key}" for key in ratios])

        expected = {name: ("common", digest(source.encode()), digest(html.encode()))
                    for name, (source, html) in corpus.cases().items()}
        for key in real.COMMON:
            name = f"doc_{key}"
            row = shared[name]["blunt"]
            expected[name] = ("document", row["source"], row["html"])
        self.assertEqual([r["case"] for r in change["cases"]], list(expected))
        for case in change["cases"]:
            self.assertEqual((case["group"], case["input_sha256"], case["html_sha256"]),
                             expected[case["case"]], case["case"])

    def test_scale_archive_plan(self):
        folder = Path(__file__).parent / "results" / "scale"
        config = json.loads((folder / "build.json").read_text(encoding="utf-8"))
        baseline = json.loads((folder.parent / "html/build.json").read_text(encoding="utf-8"))
        self.assertEqual(config["files"], baseline["files"])
        self.assertEqual(config["engines"], list(contrast.ENGINES))
        with (folder / "checks.csv").open(encoding="utf-8", newline="") as file:
            rows = list(csv.DictReader(file))
        samples = scaling.cases() | scaling.controls()
        self.assertEqual(scaling.eligible(rows, config["engines"], paired=True), list(samples))
        checks = iter(rows)
        for group, cases in (("scale", samples), ("boundary", scaling.probes())):
            for name, (source, html) in cases.items():
                raw, output = source.encode(), html.encode()
                source_hash, output_hash = digest(raw), digest(output)
                for engine in config["engines"]:
                    row = next(checks, None)
                    self.assertIsNotNone(row, (group, name, engine))
                    self.assertEqual((row["group"], row["case"], row["engine"]), (group, name, engine))
                    self.assertEqual((row["input_sha256"], row["expected"]), (source_hash, output_hash))
                    self.assertEqual(int(row["bytes"]), len(raw))
                    if group == "scale":
                        self.assertEqual(int(row["out"]), len(output))
        self.assertIsNone(next(checks, None))

        plan = bench.schedule(folder, config)
        forward = [(name, e) for i, name, e in plan if i == 0]
        self.assertEqual([(name, e) for i, name, e in plan if i == 1], forward[::-1])
        pending = iter(plan)
        expected = next(pending)
        for key, record in bench.checked_records(folder, config, plan):
            self.assertEqual(key, expected, record["utc"])
            if record["valid"]:
                expected = next(pending, None)
        self.assertIsNone(expected)

    def test_round_details_are_opt_in_and_unrounded(self):
        plan = {(i, "plain", "blunt"): {"group": "common"} for i in range(2)}
        records = [
            (key, {"valid": True, "bytes": 100, "out": 120, "repeat": 3,
                   "core": 0, "pre_cpu": 25, "working_set": 1,
                   "wall_ns": 200_000_000, "process_ns": 198_000_000,
                   "batches_ns": [100 + key[0]], "single_ns": [20, 30],
                   "peak_working_set": 1, "private_bytes": 1, "cpu": 20, "max_phase_cpu": 22})
            for key in plan
        ]
        with (
            patch.object(Path, "read_text", return_value='{"rounds": 2}'),
            patch.object(contrast.report, "schedule", return_value=plan),
            patch.object(contrast.report, "checked_records", return_value=records),
        ):
            base, = contrast.report.summary(FOLDER, 2)
            detail, = contrast.report.summary(FOLDER, 2, include_rounds=True)
        self.assertEqual(detail, {**base, "group": "common", "round_ns": (100 / 3, 101 / 3)})
        self.assertNotIn("round_ns", base)

    def test_relative_time_and_direction(self):
        best, baseline = analyze(sample({"blunt": (10, 12), "md4c": (8, 9), "pulldown": (20, 11)}))
        self.assertEqual(best["other"], "md4c")
        self.assertEqual(best["ratio"], round(11 / 8.5, 6))
        self.assertEqual(best["direction"], "higher")
        self.assertTrue(best["stable_fastest"])
        self.assertEqual(baseline["other"], "pulldown")
        self.assertEqual(baseline["direction"], "reversal")
        self.assertFalse(baseline["stable_pair"])

    def test_leader_change_and_ties(self):
        row, = analyze(sample({"blunt": (5, 6), "pulldown": (9, 10), "md4c": (8, 12)}))
        self.assertTrue(row["stable_pair"])
        self.assertFalse(row["stable_fastest"])
        left, right = analyze(sample({"blunt": (8, 6), "pulldown": (9, 10), "md4c": (8, 11)}))
        self.assertEqual(left["direction"], "tie")
        self.assertTrue(right["fastest_other"])
        self.assertFalse(right["stable_fastest"])

    def test_parse_is_separate(self):
        row, = analyze(sample({"pulldown-parse": (5, 9), "md4c-parse": (8, 10)}, "doc_005", group="document"))
        self.assertEqual((row["mode"], row["anchor"], row["pattern"]), ("parse", "pulldown-parse", "document"))
        self.assertEqual(row["direction"], "overlap")
        self.assertFalse(row["stable_pair"])

    def test_growth_uses_real_bytes_and_numeric_order(self):
        rows = sample({"blunt": (90, 180)}, "scale_refs_1024", 300, "scale")
        rows += sample({"blunt": (10, 20)}, "scale_refs_256", 100, "scale")
        result, = analyze(rows, scale=True)
        self.assertEqual((result["from_n"], result["to_n"]), (256, 1024))
        self.assertEqual((result["bytes_ratio"], result["time_ratio"], result["time_per_byte_ratio"]), (3, 9, 3))
        self.assertEqual(result["time_per_byte_direction"], "higher")

    def test_missing_or_mixed_results(self):
        plain = sample({"blunt": (5, 6), "pulldown": (5, 7)})
        parse = sample({"md4c-parse": (4, 7)})
        for rows in ([], plain + parse, plain + plain, plain + sample({"blunt": (6, 9)}, "short"), plain[:1]):
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                analyze(rows)
        with patch.object(contrast.report, "summary", side_effect=ValueError("incomplete run")):
            with self.assertRaisesRegex(ValueError, "incomplete run"):
                contrast.analyze(FOLDER)


if __name__ == "__main__":
    unittest.main()
