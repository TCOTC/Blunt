import argparse
import csv
import io
import json
import math
import re
import sys
from datetime import datetime
from hashlib import sha256
from itertools import pairwise
from pathlib import Path
from statistics import fmean, median

FILES = {"/", "/style.css", "/study.mjs", "/bridge.mjs", "/target/web/blunt.js",
         "/target/web/blunt_bg.wasm", "/markdown-it.mjs", "/marked.mjs"}
STRINGS = ["blunt", "markdown-it", "marked"]
INPUTS = ["blunt", "blunt-bytes"]
DIGEST = re.compile("[0-9a-f]{64}")
GAP = 0.005


def require(ok, message):
    if not ok:
        raise ValueError(message)


def number(value):
    return type(value) in (float, int) and math.isfinite(value)


def unique(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "duplicate JSON key")
    return obj


def load(path):
    return json.loads(path.read_text(encoding="utf-8-sig"), object_pairs_hook=unique)


def corpus(path):
    raw = path.read_bytes()
    fingerprint = sha256(raw).hexdigest()
    reader = csv.DictReader(io.StringIO(raw.decode("utf-8"), newline=""))
    require(reader.fieldnames and len(reader.fieldnames) == len(set(reader.fieldnames)), "bad CSV header")
    cases = {}
    for row in reader:
        if row["group"] not in ("common", "document"):
            continue
        name = row["case"]
        require(row["status"] == "exact" and not row["error"] and row["expected"] == row["actual"]
                and DIGEST.fullmatch(row["input_sha256"]) and DIGEST.fullmatch(row["expected"]), name)
        item = dict(group=row["group"], name=name, md_bytes=int(row["bytes"]), html_bytes=int(row["out"]),
                    md_sha256=row["input_sha256"], expected_sha256=row["expected"], checks_sha256=fingerprint)
        if name not in cases:
            cases[name] = dict(item, path=f"/cases/{len(cases)}", checked_engines=[])
        sample = cases[name]
        require(all(sample[k] == v for k, v in item.items()) and row["engine"] not in sample["checked_engines"], name)
        sample["checked_engines"].append(row["engine"])
    require(cases, "empty HTML corpus")
    for sample in cases.values():
        sample["checked_engines"].sort()
    engines = next(iter(cases.values()))["checked_engines"]
    require(set(STRINGS) <= set(engines) and all(c["checked_engines"] == engines for c in cases.values()),
            "inconsistent HTML engine coverage")
    return cases


def window(report):
    times = [report[k] for k in ("started_at", "finished_at")]
    require(all(s.endswith("Z") for s in times), "expected UTC timestamps")
    start, end = (datetime.fromisoformat(s).timestamp() for s in times)
    require(0 < start < end, "invalid report interval")
    return start, end


def interval(row):
    a, b, pct = row
    require(all(map(number, row)) and 0 < a < b and 0 <= pct <= 100, "invalid CPU observation")
    return a, b, pct


def read_meter(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        rows = [list(map(float, row)) for row in csv.reader(f)]
    previous = 0
    for row in rows:
        a, b, _ = interval(row)
        require(a >= previous, "meter out of order")
        previous = b
    return rows


def host_for(report, meter):
    start, end = window(report)
    before = None
    observations = []
    for row in meter:
        a, b, _ = row
        if b <= start:
            before = row
        elif a < end:
            observations.append(row)
        else:
            break
    require(before and observations, "meter misses start or preflight")
    return {"before": before, "observations": observations}


def load_stats(report, meter=None):
    start, end = window(report)
    host = report.get("host")
    if meter is not None:
        linked = host_for(report, meter)
        require("host" not in report or host == linked, "host differs from meter")
        host = linked
    require(host and host["observations"], "missing CPU history")
    lo, last, pre = interval(host["before"])
    require(0.20 <= last - lo <= 0.50 and last <= start, "invalid preflight interval")
    loads = []
    for row in host["observations"]:
        a, b, pct = interval(row)
        require(0.20 <= b - a <= 0.50 and 0 <= a - last <= GAP, "irregular CPU history")
        require(a < end and b > start, "extra CPU observation")
        loads.append(pct)
        last = b
    require(last + GAP >= end, "CPU history ends early")
    mean, peak = fmean(loads), max(loads)
    require(pre <= 42 and mean <= 45 and peak <= 55, f"CPU before={pre} mean={mean} peak={peak}")
    return dict(pre_cpu=pre, mean_cpu=round(mean, 3), peak_cpu=peak, observations=len(loads))


def check_page(report, build, strings=STRINGS):
    peers = strings[1:]
    fixed = FILES - {f"/{name}.mjs" for name in STRINGS[1:]}
    paths = {f"/{name}.mjs" for name in peers}
    require(len(peers) == len(paths) == 2 and strings[0] == "blunt" and not fixed & paths
            and all(re.fullmatch(r"[a-z][a-z0-9_-]*", p) and p not in INPUTS for p in peers),
            "invalid JS engine names")
    require(set(build) == fixed | paths and all(DIGEST.fullmatch(v) for v in build.values())
            and report["build_sha256"] == build, "browser build mismatch")
    require("error" not in report
            and report["hidden"] is False and report["focus_lost"] is False and report["isolated"] is True
            and isinstance(report["browser"], str) and report["browser"].strip(), "invalid foreground run")


def check_sample(sample, case, checks):
    size = case["html_bytes"]
    expected = [dict(id=e, html_bytes=size, first_difference=None) for e in checks]
    require(sample == dict(case, exact=True, checks=expected) and sample["exact"] is True
            and type(sample["md_bytes"]) is int and type(sample["html_bytes"]) is int
            and all(type(c["html_bytes"]) is int for c in sample["checks"]), "sample mismatch")


def check_all(report, cases, build, strings=STRINGS):
    check_page(report, build, strings)
    require(report["completed"] is True, "incomplete verification")
    require(report["mode"] == "all" and not report["batches"] and report["timing_valid"] is None,
            "expected verification of the full corpus")
    window(report)
    for sample, case in zip(report["samples"], cases.values(), strict=True):
        check_sample(sample, case, INPUTS + strings[1:])


def same_page(verification, report):
    page = verification.get("page")
    require(page == report.get("page") and (page is None or isinstance(page, str) and page.strip()),
            "different page")
    require(window(verification)[1] <= window(report)[0], "timing predates verification")


def verify(report, cases, build, meter=None, *, strings=STRINGS):
    check_page(report, build, strings)
    require(report["completed"] is True, "incomplete measurement")
    mode = report["mode"]
    require(mode in ("measure", "inputs") and report["timing_valid"] is True, "expected a timing report")
    engines = strings if mode == "measure" else INPUTS
    checks = INPUTS + strings[1:] if mode == "measure" else INPUTS
    sample, = report["samples"]
    case = cases[sample["name"]]
    size = case["html_bytes"]
    check_sample(sample, case, checks)
    requested = report["requested_repeats"]
    require(type(requested) is int and 1 <= requested <= 1000, "invalid repeats")
    count = min(requested, max(1, 1048576 // max(1, size + case["md_bytes"])))
    require(type(report["warmup_repeats"]) is int and report["warmup_repeats"] == min(3, count),
            "invalid warmup")
    batches = report["batches"]
    n = len(engines)
    require(len(batches) == n * n, "incomplete rotation")
    values = {engine: [] for engine in engines}
    elapsed = 0
    for i, batch in enumerate(batches):
        r, slot = divmod(i, n)
        engine = engines[(r + slot) % n]
        ms = batch["elapsed_ms"]
        require(number(ms) and ms > 0 and batch["id"] == engine and "error" not in batch
                and type(batch["round"]) is int and batch["round"] == r + 1
                and type(batch["repeats"]) is int and batch["repeats"] == count
                and type(batch["sum_output_bytes"]) is int and batch["sum_output_bytes"] == size * count,
                f"invalid batch {i + 1} ({engine})")
        values[engine].append(ms * 1e6 / count)
        elapsed += ms
    start, end = window(report)
    require(elapsed / 1000 <= end - start + GAP, "batches exceed wall time")
    load_info = load_stats(report, meter)
    return [
        dict(started_at=report["started_at"], mode=mode, case=case["name"], engine=engine, repeats=count,
             md_bytes=case["md_bytes"], median_ns=round(median(times), 2),
             rounds_ns=" ".join(f"{x:.2f}" for x in times), **load_info)
        for engine, times in values.items()
    ]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--checks", required=True, type=Path)
    parser.add_argument("--build", required=True, type=Path)
    parser.add_argument("--verification", type=Path)
    parser.add_argument("--peers", nargs=2, default=STRINGS[1:])
    parser.add_argument("--strict", action="store_true")
    parser.add_argument("--meter", type=Path)
    parser.add_argument("--save-dir", type=Path)
    parser.add_argument("reports", nargs="+", type=Path)
    args = parser.parse_args()
    cases = corpus(args.checks)
    build = load(args.build)
    meter = read_meter(args.meter) if args.meter else None
    reports, rows = {}, []
    browser = None
    strings = ["blunt", *args.peers]
    require(not args.strict or args.verification and meter, "strict review requires verification and meter")
    if args.verification:
        verification = load(args.verification)
        check_all(verification, cases, build, strings)
        require(not args.strict or verification.get("page"), "missing page identity")
        browser = verification["browser"]
    windows = []
    for path in args.reports:
        report = load(path)
        try:
            if args.verification:
                same_page(verification, report)
            rows.extend(verify(report, cases, build, meter, strings=strings))
            if meter is not None:
                report["host"] = host_for(report, meter)
            browser = browser or report["browser"]
            require(report["browser"] == browser, "different browser")
            windows.append(window(report))
            if args.save_dir:
                require(path.name not in reports, "duplicate filename")
                reports[path.name] = report
        except (KeyError, ValueError, TypeError, AttributeError) as error:
            raise SystemExit(f"{path}: {error}") from error
    require(all(a[1] <= b[0] for a, b in pairwise(sorted(windows))),
            "duplicate or overlapping browser reports")
    if args.save_dir:
        args.save_dir.mkdir(parents=True, exist_ok=True)
        require(not any(args.save_dir.iterdir()), "expected empty archive directory")
        for name, report in reports.items():
            with (args.save_dir / name).open("x", encoding="utf-8", newline="\n") as f:
                json.dump(report, f, ensure_ascii=False, allow_nan=False, indent=2)
                f.write("\n")
    writer = csv.DictWriter(sys.stdout, fieldnames=rows[0], lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)


if __name__ == "__main__":
    main()
