import argparse
import csv
import json
import statistics
import sys
from pathlib import Path

import pairs


def identity(folder, swapped):
    build = json.loads((folder / "build.json").read_text(encoding="utf-8"))
    plan = json.loads((folder / "plan.json").read_text(encoding="utf-8"))
    del plan["build"], build["programs"]
    source = build["source"]
    if build["control"] != "snapshot" or source["baseline"] == source["candidate"]:
        raise ValueError("expected two distinct source snapshots")
    if swapped:
        source["baseline"], source["candidate"] = source["candidate"], source["baseline"]
    with (folder / "memory.csv").open(encoding="utf-8", newline="") as stream:
        memory = {}
        for row in csv.DictReader(stream):
            new = (row.pop("version") == "after") != swapped
            memory[row.pop("case"), new] = row
    return build, plan, memory


def ratios(folder, accepted, swapped):
    samples = {}
    for name in accepted:
        with (folder / f"{name}.csv").open(encoding="utf-8", newline="") as stream:
            for row in csv.DictReader(stream):
                a, b = int(row["baseline_ns"]), int(row["candidate_ns"])
                samples.setdefault(row["case"], []).append(a / b if swapped else b / a)
    for case, values in samples.items():
        deciles = statistics.quantiles(values, n=10, method="inclusive")
        yield case, [round(deciles[i], 5) for i in (0, 4, 8)]


def compare(first, second, stream):
    forward, reverse = pairs.review(first), pairs.review(second)
    if identity(first, False) != identity(second, True):
        raise ValueError("expected matching inputs, build settings, plan and allocations with sources swapped")
    swapped = dict(ratios(second, reverse, True))
    writer = csv.writer(stream, lineterminator="\n")
    writer.writerow(["case", "p10", "median", "p90", "swapped_p10", "swapped_median", "swapped_p90"])
    for case, original in ratios(first, forward, False):
        writer.writerow([case, *original, *swapped[case]])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Compare two validated runs with baseline and candidate swapped.")
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    compare(args.first, args.second, sys.stdout)
