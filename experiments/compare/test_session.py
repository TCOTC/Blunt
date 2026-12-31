import csv
import io
import json
import sys
import unittest
from contextlib import nullcontext
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch


with patch.dict(sys.modules, machine=SimpleNamespace()):
    import adapter
    import bench
    import real
    import report
    import structures


SOURCE = "甲".encode()
HTML = "<p>甲</p>\n".encode()
ENGINES = ["pulldown", "comrak"]
FOLDER = Path("synthetic")


def row(case="plain", engine="pulldown", **changes):
    return {
        "case": case, "engine": engine, "group": "common", "status": "exact", "error": "",
        "bytes": str(len(SOURCE)), "out": str(len(HTML)), "input_sha256": adapter.digest(SOURCE),
        "expected": adapter.digest(HTML), "actual": adapter.digest(HTML), **changes,
    }


def checks(rows):
    text = io.StringIO()
    writer = csv.DictWriter(text, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return text.getvalue()


def jobs(rows, cases=None):
    with patch.object(Path, "open", return_value=io.StringIO(checks(rows))):
        return [(i, r["case"], r["engine"]) for i, r in bench.jobs(FOLDER, cases, ENGINES, 2)]


def measure(record, html=HTML, counters=((0, 1), (0, 2), (1, 3))):
    def start(engine, path):
        data = structures.EXPECTED["plain"].encode() if engine.endswith("-parse") else html
        return nullcontext(SimpleNamespace(html=data, error="", batch=lambda n: 100, proc=SimpleNamespace(pid=1)))

    readings = iter(counters)
    machine = SimpleNamespace(counter=lambda: next(readings), busy=lambda *_: 10, process_memory=lambda _: {},
                              process_clock=lambda _: (0, 0))
    with (
        patch.object(Path, "read_bytes", return_value=SOURCE),
        patch.object(bench, "machine", machine),
        patch.object(bench, "start", start),
        patch.object(bench, "batches", return_value=1),
    ):
        return bench.measure(record, FOLDER)


def summary(rounds=2, **changes):
    text = checks([row()])
    config = {"engines": ["pulldown"], "rounds": 2, "checks": adapter.digest(text.encode()), "core": 0}
    records = []
    for i, (repeat, duration) in enumerate(((2, 100), (5, 500))):
        records.append({
            "session": bench.session_id(config), "checks": config["checks"], "core": 0, "round": i,
            "case": "plain", "engine": "pulldown", "valid": True, "repeat": repeat,
            "wall_ns": 2_000_000_000, "process_ns": 1_980_000_000, "working_set": 1,
            "bytes": len(SOURCE), "out": len(HTML), "cpu": 10, "pre_cpu": 10, "max_phase_cpu": 12,
            "batches_ns": [duration] * (bench.BATCHES - 1) + [10**9],
            "single_ns": [100] * bench.SINGLES, "peak_working_set": 1, "private_bytes": 1,
        })
    records[0].update(changes)
    with (
        patch.object(Path, "read_text", return_value=json.dumps(config)),
        patch.object(Path, "read_bytes", return_value=text.encode()),
        patch.object(Path, "open", return_value=io.StringIO(text)),
        patch.object(bench, "records", return_value=records),
    ):
        return report.summary(FOLDER, rounds)[0]


def simulate(peaks, history=(), wait=1, pre=10, limit=None):
    text = checks([row(engine=e) for e in ENGINES])
    config = {"engines": ENGINES, "checks": adapter.digest(text.encode()), "rounds": 2, "core": 0}
    args = SimpleNamespace(folder=FOLDER, engines=ENGINES, cases=None, rounds=2, core=0, wait=wait, limit=limit)
    output = io.StringIO()

    def stream(mode="r", **kwargs):
        return nullcontext(output if mode == "a" else io.StringIO(text))

    attempts = [
        {"cpu": 20, "max_phase_cpu": peak, "repeat": 1, "batches_ns": [10] * bench.BATCHES,
         "wall_ns": 1000, "process_ns": 990,
         "single_ns": [10] * bench.SINGLES, "peak_working_set": 1, "private_bytes": 1} if peak is not None else None
        for peak in peaks
    ]
    with (
        patch.object(Path, "read_bytes", return_value=text.encode()),
        patch.object(Path, "is_file", return_value=True),
        patch.object(Path, "read_text", return_value=json.dumps(config)),
        patch.object(Path, "open", side_effect=stream),
        patch.object(bench, "build_id", return_value={"engines": ENGINES}),
        patch.object(bench, "preflight", return_value=pre),
        patch.object(bench, "measure", side_effect=attempts),
        patch.object(bench, "records", return_value=history),
    ):
        pending = bench.run(args)
    return pending, [json.loads(line) for line in output.getvalue().splitlines()]


class SessionTests(unittest.TestCase):
    def test_empty_cpu_phase(self):
        self.assertEqual(measure(row())["max_phase_cpu"], 10)
        for totals in ((1, 1, 2), (1, 2, 2), (1, 1, 1)):
            with self.subTest(totals=totals):
                self.assertIsNone(measure(row(), counters=[(0, t) for t in totals]))

    def test_cpu_counter_regression_is_not_deferred(self):
        for counters in (((0, 2), (0, 1), (0, 1)), ((0, 1), (0, 2), (0, 1)), ((1, 1), (0, 2), (1, 3))):
            with self.subTest(counters=counters), self.assertRaisesRegex(RuntimeError, "backwards"):
                measure(row(), counters=counters)

    def test_empty_cpu_phase_preserves_position(self):
        pending, rows = simulate([20, None])
        self.assertEqual((pending, len(rows)), (3, 1))
        pending, resumed = simulate([20, 20, 20], history=rows)
        self.assertEqual((pending, resumed[0]["engine"], resumed[0]["round"]), (0, "comrak", 0))

    def test_retry_preserves_counterbalance(self):
        pending, rows = simulate([20, 56, 20, 20, 20])
        self.assertEqual(pending, 0)
        self.assertEqual([(r["round"], r["engine"], r["valid"]) for r in rows], [
            (0, "pulldown", True), (0, "comrak", False), (0, "comrak", True),
            (1, "comrak", True), (1, "pulldown", True),
        ])

    def test_defer_and_resume_at_same_engine(self):
        pending, rows = simulate([20, 56, 57])
        self.assertEqual((pending, len(rows)), (3, 3))
        pending, resumed = simulate([20, 20, 20], history=rows)
        self.assertEqual((pending, resumed[0]["engine"], resumed[0]["round"]), (0, "comrak", 0))
        with self.assertRaisesRegex(ValueError, "order"):
            simulate([], history=rows + [resumed[1], resumed[2], resumed[0]])

    def test_stop_before_advancing(self):
        self.assertEqual(simulate([], pre=66), (4, []))
        for peak, kwargs in ((66, {}), (56, {"wait": 0}), (56, {"limit": 1})):
            with self.subTest(peak=peak, kwargs=kwargs):
                pending, rows = simulate([peak], **kwargs)
                self.assertEqual((pending, len(rows)), (4, 1))

    def test_reject_malformed_protocol(self):
        for reply in (b"ERR \n", b"OK +1\na", b"OK 1\na1_0 1\n", b"OK 1\na1 +1\n"):
            proc = SimpleNamespace(stdout=io.BytesIO(reply), stdin=io.BytesIO())
            with self.subTest(reply=reply), self.assertRaises(RuntimeError):
                runner = adapter.Engine(proc)
                if reply.startswith(b"OK 1\n"):
                    runner.batch(1)

    def test_subset_keeps_original_counterbalance(self):
        rows = [row(name, e) for name in ("plain", "bilingual") for e in ENGINES]
        self.assertEqual(jobs(rows, ["bilingual"]), [k for k in jobs(rows) if k[1] == "bilingual"])

    def test_duplicate_and_incompatible_checks(self):
        other = adapter.digest(b"other")
        for changes in ({"input_sha256": other}, {"expected": other, "actual": other}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                jobs([row(), row(engine="comrak", **changes)])
        with self.assertRaises(ValueError):
            jobs([row(), row(engine="comrak"), row()])

    def test_source_length_controls_throughput(self):
        with self.assertRaises(ValueError):
            measure(row(bytes="3000"))

    def test_output_length_must_match_preview(self):
        with self.assertRaises(RuntimeError):
            measure(row(out="1"))

    def test_duplicate_document_id(self):
        text = "id\tstage\th1\tbytes\tsha256\n"
        text += f"001\tok\t{adapter.digest(HTML).upper()}\t{len(SOURCE)}\t{adapter.digest(SOURCE).upper()}\n" * 2
        with (
            patch.object(Path, "open", return_value=io.StringIO(text)),
            patch.object(Path, "is_file", return_value=True),
            patch.object(Path, "read_bytes", return_value=SOURCE),
            self.assertRaises(ValueError),
        ):
            real.sources(("001",))

    def test_identical_structure_can_hide_changed_html(self):
        record = row(engine="pulldown-parse", structure=structures.EXPECTED["plain"])
        with self.assertRaises((RuntimeError, ValueError)):
            measure(record, "<p>乙</p>\n".encode())

    def test_invalid_sample_cannot_enter_summary(self):
        for changes in ({"repeat": 1.5}, {"cpu": -1}, {"single_ns": [True] * bench.SINGLES},
                        {"wall_ns": 0}, {"process_ns": 1_499_999_999}, {"process_ns": -1},
                        {"private_bytes": -1}, {"core": False}, {"working_set": 2}, {"working_set": 0},
                        {"cpu": 13}, {"peak_working_set": 1.0}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                summary(**changes)

    def test_wall_covers_warmup_batches_and_singles(self):
        wall = bench.WARM_NS + bench.BATCHES + bench.SINGLES
        sample = dict(batches_ns=[1] * bench.BATCHES, single_ns=[1] * bench.SINGLES,
                      process_ns=wall + 1, pre_cpu=bench.PRE_LIMIT)
        summary(wall_ns=wall, **sample)
        with self.assertRaisesRegex(ValueError, "incomplete process time"):
            summary(wall_ns=wall - 1, **sample)

    def test_reject_cross_session_and_reclassified_samples(self):
        for changes in ({"session": "foreign"}, {"rounds": 1}, {"round": False}, {"valid": 1}, {"cpu": True}):
            with self.subTest(changes=changes), self.assertRaises(ValueError):
                summary(**changes)

    def test_reject_unterminated_record_before_append(self):
        with (
            patch.object(Path, "exists", return_value=True),
            patch.object(Path, "open", return_value=io.StringIO('{}\n{"round":1}')),
            self.assertRaisesRegex(ValueError, "interrupted JSONL"),
        ):
            list(bench.records(FOLDER / "samples.jsonl"))

    def test_median_of_normalized_rounds(self):
        result = summary()
        self.assertEqual(result["median_ns"], 75)
        self.assertEqual(result["mib_s"], round(len(SOURCE) / 2**20 * 1e9 / 75, 2))

    def test_excluded_round_does_not_count_as_complete(self):
        with self.assertRaises(ValueError):
            summary(valid=False, cpu=48, max_phase_cpu=50)

    def test_parse_successes_and_clock_floor(self):
        for parse_only, elapsed, units, ok in ((True, 1, 2, True), (True, 1, 6, False),
                                               (False, 1, 6, True), (False, 0, 6, False)):
            stream = io.BytesIO(f"OK 3\nabc{elapsed} {units}\n".encode())
            proc = SimpleNamespace(stdout=stream, stdin=io.BytesIO())
            runner = adapter.Engine(proc, parse_only=parse_only)
            if ok:
                self.assertEqual(runner.batch(2), elapsed)
            else:
                with self.assertRaises(RuntimeError):
                    runner.batch(2)


if __name__ == "__main__":
    unittest.main()
