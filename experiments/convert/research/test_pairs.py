import csv
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

with patch.dict(sys.modules, {"machine": SimpleNamespace(), "inputs": SimpleNamespace(generate=None)}):
    with patch.object(sys, "path", sys.path.copy()):
        import pairs
        import mirror


class Review(unittest.TestCase):
    def test_named_documents_reuse_the_frozen_batch(self):
        folder = self.root / "inputs"
        forward = folder / "real_forward.md"
        reverse = folder / "real_reverse.html"
        forward.mkdir(parents=True)
        reverse.mkdir()
        for name in ("006", "033"):
            (forward / f"{name}.md").write_text("a")
            (reverse / f"{name}.html").write_text("<p>a</p>")
        self.assertEqual(pairs.select_inputs(folder, None), [forward, reverse])
        self.assertEqual(pairs.select_inputs(folder, ["033", "real_forward"]),
                         [forward, forward / "033.md"])
        with self.assertRaisesRegex(ValueError, "unknown inputs"):
            pairs.select_inputs(folder, ["050"])
        (folder / "006.md").write_text("other")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            pairs.select_inputs(folder, ["006"])

    def test_archived_general_paths(self):
        folder = Path(__file__).parent / "results" / "general"
        self.assertEqual(pairs.review(folder), ["ab1", "ba0"])

    def test_swapped_snapshots_require_matching_allocations_and_source_identity(self):
        results = Path(__file__).parent / "results"
        forward, reverse = results / "blocks", results / "blocks-swapped"
        report = io.StringIO()
        mirror.compare(forward, reverse, report)
        report.seek(0)
        rows = {row["case"]: row for row in csv.DictReader(report)}
        self.assertEqual(set(rows), set(json.loads((forward / "plan.json").read_text())["cases"]))
        with self.assertRaisesRegex(ValueError, "swapped"):
            mirror.compare(forward, forward, io.StringIO())
        _, _, memory = mirror.identity(forward, False)
        self.assertEqual(memory, mirror.identity(reverse, True)[2])
        self.assertNotEqual(memory, mirror.identity(reverse, False)[2])

    def test_mirror_takes_reciprocals_before_quantiles(self):
        accepted = [p.stem for p in self.paths]
        values = dict(mirror.distribution(self.root, accepted, True))
        self.assertEqual(values["x"], [0.5, 1.25, 2.0, 1.71, 1.71])

    def test_review_recomputes_summary_and_accounts_for_exclusions(self):
        self.summary()
        build = self.root / "build.json"
        build.write_text(json.dumps({"source": {"inputs": {"x.md": "test"}}}))
        spec = self.root / "plan.json"
        spec.write_text(json.dumps(dict(self.plan, build=pairs.digest(build))))
        plan_sha = pairs.digest(spec)
        self.memory.with_suffix(".json").write_text(json.dumps(
            dict(sha256=pairs.digest(self.memory), plan=plan_sha)))
        for path in self.paths:
            meta = dict(sha256=pairs.digest(path), plan=plan_sha, code=0, pre=20, cpu=20,
                        samples=[20], valid=True)
            path.with_suffix(".json").write_text(json.dumps(meta))
        self.assertEqual(pairs.review(self.root), ["ab0", "ba0"])
        result = self.root / "summary.csv"
        result.write_text("modified")
        with self.assertRaisesRegex(ValueError, "summary"):
            pairs.review(self.root)
        self.assertEqual(result.read_text(), "modified")
        self.paths[0].with_suffix(".json").rename(self.root / "ab1.json")
        with self.assertRaisesRegex(ValueError, "incomplete attempt"):
            pairs.review(self.root)
        self.paths[0].rename(self.root / "ab1.csv")
        with self.assertRaisesRegex(ValueError, "missing attempts"):
            pairs.review(self.root)

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.plan = {"cases": ["x"], "pairs": 2}
        self.paths = [self.root / "ab0.csv", self.root / "ba0.csv"]
        header = "case,bytes,out,round,order,repeat,baseline_ns,candidate_ns\n"
        self.paths[0].write_text(header + "x,1,9,0,ab,10,20,10\nx,1,9,1,ba,10,10,20\n")
        self.paths[1].write_text(header + "x,1,9,0,ba,7,10,20\nx,1,9,1,ab,7,20,10\n")
        self.memory = self.root / "memory.csv"
        self.memory.write_text("case,version,bytes,out,allocations,total,peak\n"
                               "x,before,1,9,3,24,12\nx,after,1,9,2,18,9\n")

    def summary(self):
        sizes = pairs.memory_sizes(self.memory, self.plan["cases"])
        pairs.summarize(self.root, self.plan, self.paths, sizes)
        with (self.root / "summary.csv").open(newline="", encoding="utf-8") as stream:
            return next(csv.DictReader(stream))

    def test_execution_order_is_independent_of_file_direction(self):
        result = self.summary()
        self.assertEqual(float(result["ab_median"]), 0.5)
        self.assertEqual(float(result["ba_median"]), 2.0)
        self.assertEqual(float(result["forward_median"]), 1.25)
        self.assertEqual(float(result["reverse_median"]), 1.25)

    def test_mismatched_reports_cannot_be_summarized(self):
        for file, old, new in [
            (self.paths[1], "x,1,9", "x,1,8"),
            (self.paths[1], "x,1,9", "x,2,9"),
            (self.paths[0], "ba,10", "ba,11"),
            (self.paths[0], "ba,10", "ab,10"),
            (self.memory, "x,after,1,9", "x,after,1,8"),
            (self.memory, "x,after,1,9,2,18,9\n", ""),
        ]:
            original = file.read_text()
            with self.subTest(file=file.name, change=new):
                file.write_text(original.replace(old, new))
                try:
                    with self.assertRaises(ValueError):
                        self.summary()
                finally:
                    file.write_text(original)

    def test_interruption_and_exclusion_are_distinct_from_fresh_paths(self):
        path = self.paths[0]
        self.assertIsNone(pairs.cached(self.root / "ab2.csv", "plan"))
        self.assertIs(pairs.cached(path, "plan"), False)
        stamp = dict(sha256=pairs.digest(path), plan="plan", code=0, pre=20, cpu=20,
                     samples=[20, 56], valid=False)
        sidecar = path.with_suffix(".json")
        sidecar.write_text(json.dumps(stamp))
        self.assertIs(pairs.cached(path, "plan"), False)
        stamp["valid"] = True
        sidecar.write_text(json.dumps(stamp))
        with self.assertRaises(ValueError):
            pairs.cached(path, "plan")
        stamp["samples"] = [20, 35]
        sidecar.write_text(json.dumps(stamp))
        self.assertIs(pairs.cached(path, "plan"), True)
        with self.assertRaises(ValueError):
            pairs.cached(path, "other-plan")

    def test_control_disables_block_trial_before_any_checkpoint(self):
        src = Path(__file__).resolve().parents[1] / "src"
        for name in ("lib.rs", "simple.rs", "markdown.rs"):
            pairs.shutil.copyfile(src / name, self.root / name)
        pairs.control(self.root)
        call = b"if let Err(fallback) = simple::blocks(&mut output, source, first)"
        branch = b"if true { render_document(&mut output, source, first)?; } else "
        self.assertIn(branch + call, (self.root / "lib.rs").read_bytes())
        self.assertEqual((self.root / "simple.rs").read_bytes(), (src / "simple.rs").read_bytes())
        (self.root / "lib.rs").write_bytes(call + b"\n" + call)
        with self.assertRaisesRegex(ValueError, "lib.rs"):
            pairs.control(self.root)

    def test_control_clones_candidate_even_if_live_tree_changes(self):
        src = self.root / "src"
        src.mkdir()
        (src / "lib.rs").write_text("if simple::blocks(&mut output, source, first).is_ok() {")
        (src / "markdown.rs").write_text("if let Some(text) = simple::blocks(source) {")
        (src / "helper.rs").write_text("frozen")
        (self.root / "paired.rs").write_text("probe")
        args = SimpleNamespace(source=src, folder=self.root / "experiment",
                               before=None, wait=0, corpus=None)
        copy = pairs.shutil.copytree

        def copy_and_edit(source, destination):
            copy(source, destination)
            (src / "helper.rs").write_text("edited")

        with (
            patch.object(pairs, "HERE", self.root),
            patch.object(pairs, "generate", return_value=[]),
            patch.object(pairs.shutil, "copytree", side_effect=copy_and_edit),
            patch.object(pairs, "require_window", side_effect=RuntimeError("before build")),
            patch.object(pairs, "compiler", side_effect=AssertionError("no compiler")),
        ):
            with self.assertRaisesRegex(RuntimeError, "before build"):
                pairs.prepare(args)
        self.assertEqual((args.folder / "baseline/helper.rs").read_text(), "frozen")
        self.assertIn("if false && simple::blocks", (args.folder / "baseline/lib.rs").read_text())
        self.assertIn("if false && let", (args.folder / "baseline/markdown.rs").read_text())
        self.assertNotIn("if false", (args.folder / "candidate/lib.rs").read_text())


if __name__ == "__main__":
    unittest.main()
