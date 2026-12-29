import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

with patch.dict(sys.modules, machine=SimpleNamespace()), patch.object(sys, "path", sys.path.copy()):
    import source_identity as audit


class SourceTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.src = self.root / "src"
        (self.src / "simple").mkdir(parents=True)
        (self.src / "lib.rs").write_bytes(b"mod simple;\n")
        (self.src / "simple.rs").write_bytes(b"#[cfg(test)]\nmod tests;\n")
        (self.src / "simple/tests.rs").write_bytes(b"original\n")
        self.inputs = self.root / "inputs"
        self.inputs.mkdir()
        (self.inputs / "x.md").write_bytes(b"text\r\n")
        for name in audit.DRIVER.values():
            file = self.root / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(b"driver\n")
        self.before = self.root / "before"
        self.before.mkdir()
        (self.before / "lib.rs").write_bytes(b"old\n")
        config = {key: audit.pairs.digest(self.root / name) for key, name in audit.DRIVER.items()}
        config.update(control="snapshot", source={
            "baseline": audit.pairs.tree(self.before),
            "candidate": audit.pairs.tree(self.src),
            "inputs": audit.pairs.tree(self.inputs),
        })
        (self.root / "build.json").write_text(json.dumps(config), encoding="utf-8")
        self.args = [str(self.root), "--source", str(self.src), "--before", str(self.before),
                     "--driver", str(self.root)]

    def check(self, status, *extra):
        output = io.StringIO()
        with redirect_stdout(output):
            self.assertEqual(audit.main([*self.args, "--build-only", *extra]), status)
        return output.getvalue()

    def test_complete_review_is_default_and_inputs_are_explicit(self):
        with patch.object(audit.pairs, "review", side_effect=ValueError("missing attempts")):
            with self.assertRaisesRegex(ValueError, "missing attempts"):
                audit.main(self.args)
        self.assertIn("inputs not checked", self.check(0))
        self.check(0, "--inputs", str(self.inputs))
        (self.inputs / "extra.md").write_bytes(b"new sample")
        self.assertIn("extra.md\textra", self.check(1, "--inputs", str(self.inputs)))

    def test_test_only_and_line_endings_both_fail(self):
        (self.src / "simple/tests.rs").write_bytes(b"edited\n")
        self.assertIn("cfg(test)\tsimple/tests.rs\tchanged", self.check(1))
        (self.src / "simple/tests.rs").write_bytes(b"original\n")
        (self.src / "lib.rs").write_bytes(b"mod simple;\r\n")
        self.assertIn("release-or-mixed\tlib.rs\tline-endings", self.check(1))

    def test_replay_requires_the_complete_recorded_digest(self):
        path = self.src / "lib.rs"
        path.write_bytes(b"mod simple;\r\n")
        output = self.check(0, "--replay-eol")
        self.assertIn("candidate\tlib.rs\treconstructed\tLF", output)
        self.assertEqual(path.read_bytes(), b"mod simple;\r\n")
        (self.inputs / "x.md").write_bytes(b"text\n")
        self.assertIn("x.md\tchanged", self.check(1, "--replay-eol", "--inputs", str(self.inputs)))
        path.write_bytes(b"mod other;\r\n")
        self.assertIn("lib.rs\tchanged", self.check(1, "--replay-eol"))

    def test_final_crlf_is_distinct_from_uniform_line_endings(self):
        blobs = {"main.rs": b"a\nb\n", "extra.rs": b"a\nb\n"}
        expected = {"main.rs": audit.digest(b"a\nb\r\n"), "extra.rs": audit.digest(b"a\r\nb\r\n")}
        with redirect_stdout(io.StringIO()) as output:
            actual = audit.replay_eol("candidate", expected, blobs)
        self.assertEqual(actual, {"main.rs": b"a\nb\r\n", "extra.rs": b"a\r\nb\r\n"})
        self.assertIn("final-CRLF", output.getvalue())

    def test_list_all_changes_without_assuming_test_scope(self):
        (self.src / "simple.rs").write_bytes(b"mod tests;\n")
        (self.src / "simple/tests.rs").rename(self.root / "old-tests.rs")
        (self.before / "extra.rs").write_bytes(b"new\n")
        (self.root / audit.DRIVER["probe"]).write_bytes(b"changed\n")
        output = self.check(1)
        self.assertIn("extra.rs\textra", output)
        self.assertIn("simple.rs\tchanged", output)
        self.assertIn("release-or-mixed\tsimple/tests.rs\tmissing", output)
        self.assertIn("probe\tchanged", output)

    def test_general_changes_only_a_private_copy(self):
        raw = {"lib.rs": b"if simple::blocks(&mut output, source, first).is_ok() {",
               "markdown.rs": b"if let Some(text) = simple::blocks(source) {"}
        baseline = audit.general(raw)
        self.assertEqual(baseline, {
            "lib.rs": b"if false && simple::blocks(&mut output, source, first).is_ok() {",
            "markdown.rs": b"if false && let Some(text) = simple::blocks(source) {",
        })
        self.assertTrue(all(b"false" not in blob for blob in raw.values()))

    def test_git_reads_raw_blobs_in_the_project(self):
        oid = b"1" * 40
        entry = b"100644 blob " + oid + b"\texperiments/convert/src/lib.rs\0"
        replies = [b"a" * 40 + b"\n", b"commit\n", entry, oid + b" blob 3\nx\r\n\n"]
        with patch.object(audit.subprocess, "check_output", side_effect=replies) as call:
            self.assertEqual(audit.read("aaaaaaa"), {"lib.rs": b"x\r\n"})
        for invocation in call.call_args_list:
            self.assertIn("--no-lazy-fetch", invocation.args[0])
            self.assertIn("--no-replace-objects", invocation.args[0])
            self.assertEqual(invocation.kwargs["cwd"], audit.ROOT)
        self.assertEqual(call.call_args.kwargs["input"], oid + b"\n")

    def test_git_rejects_ambiguous_and_incomplete_objects(self):
        with patch.object(audit, "git", return_value=b"a\nb\n"):
            with self.assertRaisesRegex(ValueError, "ambiguous"):
                audit.read("aaaaaaa")
        entry = b"100644 blob b\texperiments/convert/src/lib.rs\0"
        for reply in (b"b missing\n", b"b blob 3\nx\n", b"c blob 1\nx\n", b"b blob 1\nx\njunk"):
            with patch.object(audit, "git", side_effect=[b"a\n", b"commit\n", entry, reply]):
                with self.assertRaisesRegex(ValueError, "Git"):
                    audit.read("aaaaaaa")


if __name__ == "__main__":
    unittest.main()
