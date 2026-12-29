import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import MagicMock, patch


ROOT = Path(__file__).resolve().parents[3]
DRIVER = ROOT / "experiments/convert/research/pairs.py"
machine = SimpleNamespace(__file__=str(ROOT / "experiments/compare/machine.py"))
spec = importlib.util.spec_from_file_location("review_pairs", DRIVER)
pairs = importlib.util.module_from_spec(spec)
with patch.dict(sys.modules, {"machine": machine, "inputs": SimpleNamespace(generate=None)}):
    with patch.object(sys, "path", sys.path.copy()):
        spec.loader.exec_module(pairs)


def busy(a, b):
    return round(100 * (1 - (b[0] - a[0]) / (b[1] - a[1])), 2)


def process(*waits):
    proc = MagicMock()
    proc.__enter__.return_value = proc
    proc.wait.side_effect = waits
    return proc


def memory(*args, stdout, **kwargs):
    stdout.write(b"case,version,bytes,out,allocations,total,peak\n"
                 b"x,before,1,9,1,9,9\nx,after,1,9,1,9,9\n")


class Guardrails(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for name in ("baseline", "candidate", "inputs"):
            (self.root / name).mkdir()
        self.input = self.root / "inputs/x.md"
        self.input.write_bytes(b"x")
        for name in ("memory.exe", "time.exe", "paired.rs"):
            (self.root / name).write_bytes(b"fixture")
        build = dict(
            core=0, driver=pairs.digest(DRIVER), machine=pairs.digest(Path(machine.__file__)),
            probe=pairs.digest(self.root / "paired.rs"),
            source={k: pairs.tree(self.root / k) for k in ("baseline", "candidate", "inputs")},
            programs={k: pairs.digest(self.root / k) for k in ("memory.exe", "time.exe")},
        )
        (self.root / "build.json").write_text(json.dumps(build), encoding="utf-8")
        self.args = SimpleNamespace(folder=self.root, core=0, cases=None, pairs=2,
                                    wait=1, memory_only=False)
        machine.load = lambda _: 20
        machine.busy = busy
        machine.counter = iter([(0, 0), (80, 100), (80, 100), (160, 200)]).__next__

    def test_busy_exit_window_cannot_be_accepted(self):
        class StopAfterFirstAttempt(Exception):
            pass

        machine.counter = iter([(0, 0), (90, 100), (90, 150)]).__next__
        proc = process(subprocess.TimeoutExpired("fixture", 0.25), 0)
        with (
            patch.object(pairs.subprocess, "run", side_effect=memory),
            patch.object(pairs.subprocess, "Popen", return_value=proc),
            patch.object(pairs, "time", SimpleNamespace(monotonic=lambda: 0)),
            patch.object(pairs, "cached", side_effect=[None, StopAfterFirstAttempt]),
        ):
            with self.assertRaises(StopAfterFirstAttempt):
                pairs.run(self.args)
        meta = json.loads((self.root / "ab0.json").read_text(encoding="utf-8"))
        self.assertEqual(meta["cpu"], 40)
        self.assertFalse(meta["valid"], meta)
        self.assertEqual(meta["samples"], [10, 100])

    def test_same_size_replacement_cannot_enter_a_cached_report(self):
        def memory_probe(*args, **kwargs):
            if self.args.memory_only:
                self.input.write_bytes(b"y")
            memory(*args, **kwargs)

        def timing(*args, env, stdout, **kwargs):
            self.input.write_bytes(b"y")
            first, last = ("ba", "ab") if "BLUNT_REVERSE" in env else ("ab", "ba")
            stdout.write(("case,bytes,out,round,order,repeat,baseline_ns,candidate_ns\n"
                          f"x,1,9,0,{first},1,10,9\nx,1,9,1,{last},1,10,9\n").encode())
            return process(0)

        with (
            patch.object(pairs.subprocess, "run", side_effect=memory_probe),
            patch.object(pairs.subprocess, "Popen", side_effect=timing),
            patch.object(pairs, "time", SimpleNamespace(monotonic=lambda: 0)),
        ):
            for memory_only in (True, False):
                with self.subTest(memory_only=memory_only):
                    self.args.memory_only = memory_only
                    self.input.write_bytes(b"x")
                    with self.assertRaises(ValueError):
                        pairs.run(self.args)
                    self.assertFalse((self.root / "summary.csv").exists())
                    if memory_only:
                        self.assertFalse((self.root / "memory.csv").exists())
                    else:
                        self.assertFalse((self.root / "ab0.json").exists())


if __name__ == "__main__":
    unittest.main()
