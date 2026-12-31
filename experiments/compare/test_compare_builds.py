import csv
import json
import sys
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

with patch.dict(sys.modules, machine=SimpleNamespace()):
    import adapter
    import bench
    import compare_builds


def config():
    files = "adapter.py bench.py machine.py blunt-compare.exe md4c.exe lute.exe"
    return dict(system="windows", cpu="test", python="test", threads=4, core=1, rounds=2,
                engines=["blunt", "pulldown", "comrak", "md4c", "lute"],
                files={name: "a" * 64 for name in files.split()}, checks="a" * 64)


def fixture(folder, *, final=False, source=b"x", html=b"y", cases=("a", "b"), edit=None):
    folder.mkdir()
    build = config()
    if final:
        build["files"]["blunt-compare.exe"] = "b" * 64
    checks = folder / "checks.csv"
    with checks.open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow("case group engine status error bytes out input_sha256 expected actual".split())
        for name in cases:
            for engine in build["engines"]:
                writer.writerow([name, "common", engine, "exact", "", len(source), len(html),
                                 adapter.digest(source), adapter.digest(html), adapter.digest(html)])
    build["checks"] = adapter.digest(checks.read_bytes())
    (folder / "build.json").write_text(json.dumps(build), encoding="utf-8")
    times = [50, 90, 88, 110, 80] if final else [100, 70, 72, 100, 100]
    rows = []
    for i, name, engine in bench.schedule(folder, build):
        time = times[build["engines"].index(engine)] * (1 + i)
        rows.append(dict(session=bench.session_id(build), checks=build["checks"], core=1, round=i,
                         case=name, engine=engine, bytes=len(source), out=len(html), valid=True,
                         pre_cpu=20, cpu=25, max_phase_cpu=30, wall_ns=200_000_000, process_ns=196_000_000,
                         repeat=2, batches_ns=[2 * time] * bench.BATCHES, single_ns=[time] * bench.SINGLES,
                         working_set=100, peak_working_set=100, private_bytes=30))
    if edit:
        edit(rows)
    with (folder / "samples.jsonl").open("w", encoding="utf-8", newline="") as file:
        for row in rows:
            print(json.dumps(row), file=file)


class CompareBuilds(unittest.TestCase):
    def pair(self, **changes):
        with tempfile.TemporaryDirectory() as tmp:
            a, b = Path(tmp) / "a", Path(tmp) / "b"
            fixture(a)
            fixture(b, final=True, **changes)
            return compare_builds.compare(a, b)

    def test_same_executable_and_drift(self):
        def retry(rows):
            rows.insert(0, dict(rows[0], valid=False, cpu=55, max_phase_cpu=55))

        result = self.pair(edit=retry)
        self.assertEqual(result["changed_engines"], ["blunt", "pulldown", "comrak"])
        case = result["cases"][0]
        self.assertEqual(case["before"]["round_ns"], [100, 200])
        self.assertEqual(case["after"]["median_ns"], 75)
        self.assertEqual(case["after"]["excluded"], 1)
        self.assertEqual(case["p95_ratio"], 0.5)
        self.assertEqual(case["blunt"]["ratio"], 0.5)
        self.assertEqual(case["before"]["fastest"], ["pulldown"])
        self.assertEqual(case["after"]["fastest"], ["lute"])
        self.assertTrue(case["fastest_changed"])
        self.assertEqual(case["control_range"], [0.8, 1.1])

    def test_impossible_retry(self):
        with self.assertRaisesRegex(ValueError, "inconsistent load"):
            self.pair(edit=lambda rows: rows.insert(0, dict(rows[0], valid=False, pre_cpu=bench.PRE_LIMIT + 1)))

    def test_build_guards(self):
        old = config()
        for edit in (dict(cpu="other"), dict(core=0), dict(engines=old["engines"][:-1]),
                     dict(engines=old["engines"][::-1]), dict(files={}),
                     dict(files={**old["files"], "bench.py": "b" * 64})):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                compare_builds.builds(old, dict(old, **edit))

    def test_node_dependencies(self):
        old = dict(config(), engines=["blunt", "markdown-it", "marked"], node="v1", node_options="a" * 64)
        for name in ("engine.mjs", "pnpm-lock.yaml", "marked.esm.js", "markdown-it.mjs"):
            old["files"][name] = "a" * 64
        new = deepcopy(old)
        new["files"]["marked.esm.js"] = "b" * 64
        self.assertEqual(compare_builds.builds(old, new)["controls"], ["markdown-it"])
        new["node"] = "v2"
        self.assertEqual(compare_builds.builds(old, new)["controls"], [])

    def test_input_output_and_schedule(self):
        for edit in (dict(source=b"z"), dict(html=b"z"), dict(cases=("a",)), dict(cases=("b", "a")),
                     dict(edit=lambda rows: rows.pop())):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                self.pair(**edit)

    def test_order_across_cases(self):
        def swap(rows):
            rows.insert(0, rows.pop(len(config()["engines"])))

        with self.assertRaisesRegex(ValueError, "global sample order"):
            self.pair(edit=swap)


if __name__ == "__main__":
    unittest.main()
