import argparse
import csv
import json
import subprocess
import sys
from hashlib import sha256
from pathlib import Path

import audit
from audit import require


def status(item, engine, expected):
    require(item["id"] == engine, "unexpected engine order")
    if "error" in item:
        require(set(item) == {"id", "error"} and isinstance(item["error"], str) and item["error"],
                "invalid engine failure")
        return "error"
    size, offset = item["html_bytes"], item["first_difference"]
    require(type(size) is int and size >= 0, "invalid output size")
    if offset is None:
        require(size == len(expected) and set(item) == {"id", "html_bytes", "first_difference"},
                "invalid exact response")
        return "exact"
    require(type(offset) is int and 0 <= offset <= min(size, len(expected)), "invalid byte offset")
    actual = item["actual_byte"]
    wanted = expected[offset] if offset < len(expected) else None
    require(type(item["expected_byte"]) is type(wanted) and item["expected_byte"] == wanted
            and actual != wanted and (actual is None if offset == size else type(actual) is int and 0 <= actual < 256),
            "invalid byte difference")
    return "different"


def inspect(report, build, frames, strings=audit.STRINGS, *, group="trace"):
    audit.check_page(report, build, strings)
    audit.window(report)
    require(report.get("page") and report["mode"] == "all" and report["timing_valid"] is None
            and report["batches"] == [] and frames, "expected a full trace verification")
    rows = []
    engines = audit.INPUTS + strings[1:]
    for index, (sample, frame) in enumerate(zip(report["samples"], frames, strict=True)):
        name, source, html = frame
        md, expected = source.encode(), html.encode()
        metadata = dict(group=group, path=f"/cases/{index}", name=name,
                        md_bytes=len(md), html_bytes=len(expected),
                        md_sha256=sha256(md).hexdigest(), expected_sha256=sha256(expected).hexdigest())
        require({k: v for k, v in sample.items() if k not in ("exact", "checks")} == metadata
                and type(sample["md_bytes"]) is int and type(sample["html_bytes"]) is int, name)
        exact = True
        for item, engine in zip(sample["checks"], engines, strict=True):
            result = status(item, engine, expected)
            exact &= result == "exact"
            rows.append((name, len(md), engine, result, item.get("first_difference")))
        require(sample["exact"] is exact, "incorrect frame verdict")
    require(report["completed"] is all(row[3] == "exact" for row in rows), "incorrect trace verdict")
    return rows


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--distance", type=int, default=64)
    parser.add_argument("--peers", nargs=2, default=audit.STRINGS[1:])
    args = parser.parse_args()
    emit = Path(__file__).resolve().parent / "traces/emit.mjs"
    frames = json.loads(subprocess.check_output(["node", emit, str(args.distance), "--frames"], timeout=30))
    report = audit.load(args.folder / "verify.json")
    rows = inspect(report, audit.load(args.folder / "build.json"), frames, ["blunt", *args.peers])
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(("frame", "input_bytes", "engine", "status", "first_difference"))
    writer.writerows(rows)
    if not report["completed"]:
        raise SystemExit("trace contains byte differences or failures")


if __name__ == "__main__":
    main()
