import unittest
from copy import deepcopy
from hashlib import sha256

import audit
import trace_audit
from test_audit import BUILD, fixture


class SessionTests(unittest.TestCase):
    def test_page_and_order(self):
        report, _ = fixture()
        report["page"] = "page-a"
        earlier = dict(page="page-a", started_at="1970-01-01T00:01:39.000Z", finished_at=report["started_at"])
        audit.same_page(earlier, report)
        for bad in (dict(earlier, page="page-b"), dict(earlier, page=None), report):
            with self.assertRaises(ValueError):
                audit.same_page(bad, report)

    def test_replacement_requires_matching_build_and_batches(self):
        report, cases = fixture()
        strings = ["blunt", "markdown-it", "custom"]
        with self.assertRaises(ValueError):
            audit.verify(report, cases, BUILD, strings=strings)
        build = report["build_sha256"]
        build["/custom.mjs"] = build.pop("/marked.mjs")
        with self.assertRaises(ValueError):
            audit.verify(report, cases, build, strings=strings)
        for item in report["samples"][0]["checks"] + report["batches"]:
            if item["id"] == "marked":
                item["id"] = "custom"
        self.assertEqual([row["engine"] for row in audit.verify(report, cases, build, strings=strings)], strings)

    def test_trace_requires_all_frames_and_consistent_mismatches(self):
        report, _ = fixture()
        html = "<p>甲</p>\n"
        frames = [["unicode/edit", "甲", html]]
        sample, = report["samples"]
        for key in ("checked_engines", "checks_sha256"):
            del sample[key]
        sample.update(group="trace", name=frames[0][0], path="/cases/0", md_bytes=3,
                      html_bytes=len(html.encode()), md_sha256=sha256("甲".encode()).hexdigest(),
                      expected_sha256=sha256(html.encode()).hexdigest())
        for check in sample["checks"]:
            check["html_bytes"] = sample["html_bytes"]
        report.update(mode="all", page="page-a", timing_valid=None, batches=[])
        trace_audit.inspect(report, BUILD, frames)
        with self.assertRaises(ValueError):
            trace_audit.inspect(report, BUILD, frames * 2)
        sample["exact"] = report["completed"] = False
        sample["checks"][-1].update(first_difference=3, expected_byte=html.encode()[3], actual_byte=ord("x"))
        self.assertEqual(trace_audit.inspect(report, BUILD, frames)[-1][3], "different")
        broken = deepcopy(report)
        broken["samples"][0]["checks"][-1]["expected_byte"] = 0
        for bad in (broken, dict(report, completed=True), dict(report, focus_lost=True)):
            with self.assertRaises(ValueError):
                trace_audit.inspect(bad, BUILD, frames)


if __name__ == "__main__":
    unittest.main()
