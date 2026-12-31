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
    import document_audit as audit

HTML = b"<p>a &amp; b</p>\n"
ROW = dict(id="002", path="docs/test.md", bytes="2", sha256=audit.adapter.digest(b"a\n").upper(),
           h1=audit.adapter.digest(HTML).upper(), stage="ok", error="")


def reply(html=HTML, error=""):
    return nullcontext(SimpleNamespace(html=html, error=error))


class Coverage(unittest.TestCase):
    def compare(self, row, *responses):
        with patch.object(audit, "frozen_input", return_value="verified"), \
             patch.object(audit.adapter, "ENGINES", audit.adapter.ENGINES[:len(responses)]), \
             patch.object(audit.adapter, "start", side_effect=responses):
            return audit.document(row)

    def test_line_and_byte_limits(self):
        self.assertEqual(audit.first_range(b"a\nb\n", b"a\n\nb\n"),
                         dict(line=2, first_byte=2, reference_end=2, actual_end=3))
        self.assertEqual(audit.first_range(b"a\n", b"a"),
                         dict(line=1, first_byte=1, reference_end=2, actual_end=1))
        self.assertEqual(audit.first_range("木\nx".encode(), "本\ny".encode()),
                         dict(line=1, first_byte=2, reference_end=4, actual_end=4))

    def test_mixed_outputs(self):
        rows, failed = self.compare(ROW, reply(), reply(b"<p>a &#38; b</p>\n"),
                                    reply(b"<p>z</p>\n"), reply(b"<aside>z</aside>\n"))
        self.assertFalse(failed)
        self.assertEqual([r["status"] for r in rows], ["exact", "equivalent", "different", "unclassified"])
        self.assertEqual(rows[1]["first_byte"], 6)
        self.assertEqual((rows[2]["kind"], rows[2]["token"]), ("text", 1))
        self.assertEqual(rows[3]["unsupported"], "actual")

    def test_baseline_drift(self):
        rows, failed = self.compare(ROW, reply(b""), reply())
        self.assertTrue(failed)
        self.assertEqual(rows[0]["status"], "drift")
        self.assertTrue(rows[1]["h1_match"])
        self.assertEqual(rows[1]["status"], "no_reference")
        self.assertNotIn("first_byte", rows[1])

    def test_peer_failure_keeps_baseline(self):
        rows, failed = self.compare(ROW, reply(), RuntimeError("private"), reply(b"", "bad"), reply())
        self.assertTrue(failed)
        self.assertEqual([r["status"] for r in rows], ["exact", "adapter_error", "engine_error", "exact"])
        self.assertNotIn("private", str(rows))

    def test_policy(self):
        policy = dict(ROW, id="050", h1="-", stage="h1", error="Destination")
        rows, failed = self.compare(policy, reply(b"", "Destination"), reply())
        self.assertFalse(failed)
        self.assertEqual([r["status"] for r in rows], ["rejected", "accepted"])
        self.assertNotIn("h1_match", rows[1])
        self.assertTrue(self.compare(policy, reply(), reply())[1])
        self.assertTrue(self.compare(policy, reply(b"", "other"), reply())[1])

    def test_changed_input_discards_all_outputs(self):
        with patch.object(audit, "frozen_input", side_effect=["verified", "mismatch"]), \
             patch.object(audit.adapter, "start", side_effect=lambda *_: reply()):
            rows, failed = audit.document(ROW)
        self.assertTrue(failed)
        self.assertEqual(len(rows), len(audit.adapter.ENGINES))
        self.assertTrue(all(r["status"] == "discarded" and "actual_sha256" not in r for r in rows))

    def test_full_denominator(self):
        with tempfile.TemporaryDirectory() as tmp, \
             patch.object(audit.real, "FROZEN", Path(tmp).resolve()), \
             patch.object(audit.recover, "records", return_value=([ROW, dict(ROW, id="003")], b"")), \
             patch.object(audit, "build", return_value={}), \
             patch.object(audit.adapter, "start") as start:
            folder = Path(tmp) / "result"
            (Path(tmp) / "002.md").write_bytes(b"a\r\n")
            self.assertEqual(audit.audit(folder), 1)
            start.assert_not_called()
            summary = json.loads((folder / "summary.json").read_text(encoding="utf-8"))
            self.assertEqual(summary["failed_documents"], ["002", "003"])
            with (folder / "coverage.csv").open(encoding="utf-8", newline="") as file:
                rows = list(csv.DictReader(file))
            self.assertEqual(len(rows), 2 * len(audit.adapter.ENGINES))
            self.assertEqual({r["input"] for r in rows}, {"mismatch", "unavailable"})
            self.assertTrue(all(r["status"] == "not_run" for r in rows))


if __name__ == "__main__":
    unittest.main()
