import csv
import io
import sys
import unittest
from contextlib import redirect_stdout
from copy import deepcopy
from pathlib import Path
from unittest.mock import Mock, patch

import audit


BUILD = {name: "c" * 64 for name in audit.FILES}
METER = [[99.39, 99.69, 100], [99.69, 99.99, 42], [99.9901, 100.2901, 35],
         [100.2902, 100.5902, 55], [100.5902, 100.8902, 100]]


def manifest():
    text = "group,case,engine,status,error,bytes,out,input_sha256,expected,actual\n"
    for name in ("blunt", "markdown-it", "marked"):
        text += f"common,plain,{name},exact,,1024,3072,{'a' * 64},{'b' * 64},{'b' * 64}\n"
    return text.encode()


def fixture(mode="measure"):
    cases = audit.corpus(Mock(read_bytes=Mock(return_value=manifest())))
    if mode == "measure":
        checks = ["blunt", "blunt-bytes", "markdown-it", "marked"]
        order = [["blunt", "markdown-it", "marked"], ["markdown-it", "marked", "blunt"],
                 ["marked", "blunt", "markdown-it"]]
    else:
        checks = ["blunt", "blunt-bytes"]
        order = [checks, list(reversed(checks))]
    sample = dict(cases["plain"], exact=True, checks=[
        dict(id=engine, html_bytes=3072, first_difference=None) for engine in checks
    ])
    batches = [
        dict(round=i, id=engine, repeats=256, elapsed_ms=10.24, sum_output_bytes=786432)
        for i, engines in enumerate(order, 1) for engine in engines
    ]
    report = dict(
        mode=mode, browser="synthetic", completed=True, timing_valid=True, hidden=False,
        focus_lost=False, isolated=True, requested_repeats=333, warmup_repeats=3,
        build_sha256=BUILD.copy(), samples=[sample], batches=batches,
        started_at="1970-01-01T00:01:40.100Z", finished_at="1970-01-01T00:01:40.520Z",
        host={"before": METER[1][:], "observations": deepcopy(METER[2:4])},
    )
    return report, cases


class AuditTests(unittest.TestCase):
    def test_archived_samples(self):
        results = Path(__file__).resolve().parents[1] / "results"
        for root, checks, strict in ((results, "html", False), (results / "containers", "documents", True)):
            run = root / "browser"
            argv = ["audit", "--checks", str(root / checks / "checks.csv"), "--build", str(run / "build.json"),
                    "--verification", str(run / "verify.json")]
            if strict:
                argv.extend(["--strict", "--meter", str(run / "meter.csv")])
            with self.subTest(archive=run):
                samples = sorted((run / "samples").glob("*.json"))
                output = io.StringIO()
                with patch.object(sys, "argv", argv + list(map(str, samples))), redirect_stdout(output):
                    audit.main()
                with (run / "timing.csv").open(encoding="utf-8-sig", newline="") as file:
                    expected = list(csv.DictReader(file))
                output.seek(0)
                self.assertEqual(expected, list(csv.DictReader(output)))

            if strict:
                excluded = sorted((run / "excluded").glob("*.json"))
                self.assertEqual([p.stem for p in excluded], ["d4-a2", "d4-b21", "d4-b23", "d4-b3"])
                for path in excluded:
                    with self.subTest(excluded=path.name), patch.object(sys, "argv", [*argv, str(path)]):
                        with self.assertRaisesRegex(SystemExit, ": CPU before="):
                            audit.main()

    def test_reference_documents(self):
        root = Path(__file__).resolve().parents[1] / "results/references"
        build = audit.load(root / "browser/build.json")
        audit.check_all(audit.load(root / "browser/verify.json"), audit.corpus(root / "documents/checks.csv"), build)
        for distance in (64, 256):
            self.assertEqual(audit.load(root / f"trace{distance}/build.json"), build)

    def test_complete_corpus(self):
        report, cases = fixture()
        report.update(mode="all", timing_valid=None, batches=[])
        audit.check_all(report, cases, BUILD)
        report["samples"] *= 2
        with self.assertRaises(ValueError):
            audit.check_all(report, cases, BUILD)
        report["samples"] = []
        with self.assertRaises(ValueError):
            audit.check_all(report, cases, BUILD)

    def test_meter_window_and_cost(self):
        for mode, count in (("inputs", 2), ("measure", 3)):
            report, cases = fixture(mode)
            host = report.pop("host")
            self.assertEqual(audit.host_for(report, METER), host)
            rows = audit.verify(report, cases, BUILD, METER)
            self.assertEqual(len(rows), count)
            self.assertEqual(rows[0]["mean_cpu"], 45)
            self.assertEqual(rows[0]["median_ns"], 40000)
            report["host"] = host
            self.assertEqual(audit.verify(report, cases, BUILD), rows)
            report["host"]["before"][2] -= 1
            with self.assertRaises(ValueError):
                audit.verify(report, cases, BUILD, METER)

    def test_reject_incomplete_rotation(self):
        for mode in ("inputs", "measure"):
            report, cases = fixture(mode)
            report["batches"][-2:] = reversed(report["batches"][-2:])
            with self.assertRaises(ValueError):
                audit.verify(report, cases, BUILD)

    def test_reject_tampered_runs(self):
        for path, value in (
            (("hidden",), True), (("focus_lost",), True), (("completed",), 1),
            (("build_sha256", "/study.mjs"), "a" * 64), (("samples", 0, "path"), "/cases/2"),
            (("samples", 0, "checks", 3, "first_difference"), 0),
            (("samples", 0, "checks_sha256"), "a" * 64), (("warmup_repeats",), 1),
            (("batches", 0, "elapsed_ms"), float("nan")), (("batches", 1, "elapsed_ms"), 430),
            (("batches", 2, "repeats"), 333), (("batches", 2, "sum_output_bytes"), 0),
            (("host", "before", 2), 43), (("host", "observations", 0, 2), 36),
            (("host", "observations", 1, 2), 56), (("host", "observations", 1, 0), 100.301),
            (("host", "observations"), METER[2:3]), (("host", "observations"), METER[2:]),
        ):
            report, cases = fixture()
            parent = report
            for key in path[:-1]:
                parent = parent[key]
            parent[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(ValueError):
                audit.verify(report, cases, BUILD)


if __name__ == "__main__":
    unittest.main()
