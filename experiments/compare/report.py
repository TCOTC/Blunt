import argparse
import csv
import json
import statistics
from collections import defaultdict
from pathlib import Path

from adapter import WORK
from bench import PRE_LIMIT, WARM_NS, checked_records, schedule


def check_measurement(row, label):
    counters = ("core", "bytes", "out", "working_set", "peak_working_set", "private_bytes")
    if not (all(type(row.get(k)) is int and row[k] >= 0 for k in counters)
            and row["peak_working_set"] >= row["working_set"] > 0):
        raise ValueError(f"{label}: sample counters")
    if not (row["pre_cpu"] <= PRE_LIMIT and row["cpu"] <= row["max_phase_cpu"]):
        raise ValueError(f"{label}: inconsistent load")
    wall = row["wall_ns"]
    if not (type(wall) is int and wall >= WARM_NS + sum(row["batches_ns"]) + sum(row["single_ns"])):
        raise ValueError(f"{label}: incomplete process time")
    return wall


def summary(folder, rounds, allow_partial=False, *, include_rounds=False):
    config = json.loads((folder / "build.json").read_text(encoding="utf-8"))
    if rounds != config.get("rounds"):
        raise ValueError("round count differs from session")
    expected = schedule(folder, config)
    grouped = defaultdict(list)
    rejected = defaultdict(int)
    accepted = set()
    for key, record in checked_records(folder, config, expected):
        check_measurement(record, key)
        if not record["valid"]:
            rejected[key[1:]] += 1
            continue
        accepted.add(key)
        grouped[key[1:]].append(record)
    pending = expected.keys() - accepted
    print(f"{len(accepted)}/{len(expected)} accepted, {sum(rejected.values())} excluded, {len(pending)} pending")
    if pending and not allow_partial:
        raise ValueError(f"incomplete run, e.g. {min(pending)}")

    rows = []
    for _, name, engine in expected:
        group = grouped.pop((name, engine), None)
        if not group:
            continue
        means = [[t / r["repeat"] for t in r["batches_ns"]] for r in group]
        medians = [statistics.median(values) for values in means]
        median = statistics.median(medians)
        singles = [t for r in group for t in r["single_ns"]]
        size = group[0]["bytes"]
        rows.append({
            "case": name, "engine": engine, "rounds": len(group),
            "excluded": rejected[name, engine], "bytes": size, "out": group[0]["out"],
            "median_ns": round(median, 1),
            "mib_s": round(size / 2**20 * 1e9 / median, 2),
            "round_spread_pct": round(100 * (max(medians) / min(medians) - 1), 2),
            "single_p50_ns": round(statistics.median(singles)),
            "single_p95_ns": round(statistics.quantiles(singles, n=20, method="inclusive")[-1]),
            "peak_working_set": max(r["peak_working_set"] for r in group),
            "private_bytes": round(statistics.median(r["private_bytes"] for r in group)),
            "cpu_pct": round(statistics.mean(r["cpu"] for r in group), 2),
            "min_process_pct": round(100 * min(r["process_ns"] / r["wall_ns"] for r in group), 2),
            "max_phase_cpu_pct": max(r["max_phase_cpu"] for r in group),
        })
        if include_rounds:
            rows[-1].update(group=expected[0, name, engine]["group"], round_ns=tuple(medians))
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", type=Path, default=WORK / "run")
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--partial", action="store_true")
    args = parser.parse_args()
    results = summary(args.folder, args.rounds, args.partial)
    if results:
        name = "partial.csv" if args.partial else "timing.csv"
        target = args.folder / name
        staged = target.with_suffix(".csv.part")
        with staged.open("w", encoding="utf-8", newline="") as file:
            writer = csv.DictWriter(file, fieldnames=results[0].keys(), lineterminator="\n")
            writer.writeheader()
            writer.writerows(results)
        staged.replace(target)
