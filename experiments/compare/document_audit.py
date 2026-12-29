import argparse
import csv
import json
import os
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

import adapter
import bench
import check
import machine
import real
import recover
import semantics

COLUMNS = ("id origin prior bytes input_sha256 input h1 expected_rejection baseline "
           "engine status error out actual_sha256 h1_match line first_byte reference_end "
           "actual_end unsupported kind token").split()


def first_range(reference, actual):
    first = next((i for i, (a, b) in enumerate(zip(reference, actual)) if a != b),
                 min(len(reference), len(actual)))
    left, right = len(reference), len(actual)
    while min(left, right) > first and reference[left - 1] == actual[right - 1]:
        left -= 1
        right -= 1
    left = reference.find(b"\n", first, left) + 1 or left
    right = actual.find(b"\n", first, right) + 1 or right
    return dict(line=reference.count(b"\n", 0, first) + 1, first_byte=first,
                reference_end=left, actual_end=right)


def signature_difference(reference, actual):
    def tokens(data):
        try:
            return semantics.signature(data)
        except ValueError:
            return None

    left, right = tokens(reference), tokens(actual)
    if left is None or right is None:
        side = "both" if left is right else "reference" if left is None else "actual"
        return dict(unsupported=side)
    for i, (a, b) in enumerate(zip(left, right)):
        if a != b:
            kind = "element" if a[0] != b[0] else "text" if a[0] == "#" else "attribute"
            return dict(token=i, kind=kind)
    return dict(token=min(len(left), len(right)), kind="length")


def frozen_input(path, row):
    try:
        if path.is_symlink() or path.resolve() != path or not path.is_file():
            return "unavailable"
        data = path.read_bytes()
        if not real.matches(row, data):
            return "mismatch"
        data.decode("utf-8")
    except (OSError, RuntimeError, UnicodeError):
        return "unreadable"
    return "verified"


def render(path, engine, policy, h1, reference):
    try:
        with adapter.start(engine, path) as runner:
            html, error = runner.html, runner.error
    except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
        return dict(status="adapter_error", error=type(exc).__name__), None
    if error:
        code = error if re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]{0,47}", error) else "Other"
        return dict(status="rejected" if error == policy else "engine_error", error=code), None

    digest = adapter.digest(html)
    result = dict(actual_sha256=digest, out=len(html))
    if policy:
        result["status"] = "accepted"
        return result, None
    result["h1_match"] = digest == h1
    if engine == "blunt":
        if digest != h1:
            return dict(result, status="drift"), None
        reference = html
    if reference is None:
        return dict(result, status="no_reference"), None
    status = check.classify(html, reference)
    if status != "exact":
        result.update(first_range(reference, html))
    if status in ("different", "unclassified"):
        result.update(signature_difference(reference, html))
    return dict(result, status=status), html


def document(row, inputs=None):
    key, policy = row["id"], row["error"]
    if not re.fullmatch("[0-9]{3}", key) or not (
        row["h1"] == "-" if policy else re.fullmatch("[0-9A-F]{64}", row["h1"])
    ):
        raise ValueError(f"invalid history for {key}")
    h1 = "" if policy else row["h1"].lower()
    path = (inputs or real.FROZEN) / f"{key}.md"
    prior = "common" if key in real.COMMON else "boundary" if key in real.BOUNDARIES else "additional"
    origin = row["path"].split("/")[1] if row["path"].startswith(".tmp/") else "blunt"
    if row["path"].startswith(recover.GO_PREFIX):
        origin = row["revision"].split("@")[0]
    info = dict(id=key, origin=origin, prior=prior, bytes=row["bytes"],
                input_sha256=row["sha256"].lower(), h1=h1, expected_rejection=policy)
    status = frozen_input(path, row)
    outputs = {}
    reference = None
    if status == "verified":
        for engine in adapter.ENGINES:
            outputs[engine], html = render(path, engine, policy, h1, reference)
            if engine == "blunt":
                reference = html
        if frozen_input(path, row) != "verified":
            status = "changed"
            outputs.clear()
    expected = "rejected" if policy else "exact"
    baseline = outputs.get("blunt", {}).get("status", "unavailable")
    info.update(input=status, baseline=baseline)
    fallback = "discarded" if status == "changed" else "not_run"
    results = [dict(info, engine=engine, **outputs.get(engine, {"status": fallback}))
               for engine in adapter.ENGINES]
    failed = baseline != expected or any(r["status"].endswith("_error") for r in results)
    return results, failed


def build():
    try:
        metadata = bench.build_id(adapter.ENGINES)
        for source in (__file__, check.__file__, real.__file__, recover.__file__, semantics.__file__):
            path = Path(source)
            metadata["files"][path.name] = adapter.digest(path.read_bytes())
        return metadata
    except (OSError, subprocess.SubprocessError):
        return None


def audit(folder, inputs=None):
    rows, _ = recover.records()
    if adapter.ENGINES[0] != "blunt" or len(set(adapter.ENGINES)) != len(adapter.ENGINES):
        raise ValueError("expected Blunt first and distinct engines")
    folder.mkdir(parents=True)
    before = build()
    failed, results, strata, origins = [], [], {}, Counter()
    for row in rows:
        entries, failure = document(row, inputs)
        if failure:
            failed.append(row["id"])
        results.extend(entries)
        origins[entries[0]["origin"]] += 1
        prior = "policy" if row["error"] else entries[0]["prior"]
        counts = strata.setdefault(prior, {})
        for item in entries:
            counts.setdefault(item["engine"], Counter())[item["status"]] += 1

    stable = before is not None and before == build()
    with (folder / "coverage.csv").open("x", encoding="utf-8", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=COLUMNS, lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
    summary = dict(manifest=recover.MANIFEST_HASH, history=bench.session_id(rows),
                   documents=len(rows), origins=origins, engines=adapter.ENGINES, statuses=strata,
                   build=before, build_verified=stable, failed_documents=failed,
                   coverage_sha256=adapter.digest((folder / "coverage.csv").read_bytes()))
    staged = folder / "summary.json.part"
    with staged.open("x", encoding="utf-8", newline="") as file:
        json.dump(summary, file, ensure_ascii=False, indent=2)
        file.write("\n")
    staged.replace(folder / "summary.json")
    return int(bool(failed) or not stable)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    parser.add_argument("--core", type=int, default=(os.cpu_count() or 1) - 1)
    parser.add_argument("--inputs", type=Path, default=real.FROZEN)
    args = parser.parse_args()
    machine.isolate(args.core)
    sys.exit(audit(args.output.resolve(), args.inputs.resolve()))
