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


def distribution(folder, accepted, swapped):
    samples = {}
    for name in accepted:
        with (folder / f"{name}.csv").open(encoding="utf-8", newline="") as stream:
            for row in csv.DictReader(stream):
                a, b = int(row["baseline_ns"]), int(row["candidate_ns"])
                before, after = (b, a) if swapped else (a, b)
                repeat = int(row["repeat"])
                samples.setdefault(row["case"], []).append((after / before, before / repeat, after / repeat))
    for case, values in samples.items():
        ratios, before, after = zip(*values)
        deciles = statistics.quantiles(ratios, n=10, method="inclusive")
        yield case, [*(round(deciles[i], 5) for i in (0, 4, 8)),
                     round(statistics.median(before), 2), round(statistics.median(after), 2)]


def compare(first, second, stream):
    forward, reverse = pairs.review(first), pairs.review(second)
    if identity(first, False) != identity(second, True):
        raise ValueError("expected matching inputs, build settings, plan and allocations with sources swapped")
    swapped = dict(distribution(second, reverse, True))
    writer = csv.writer(stream, lineterminator="\n")
    fields = ["p10", "median", "p90", "before_ns", "after_ns"]
    writer.writerow(["case", *fields, *("swapped_" + name for name in fields)])
    for case, original in distribution(first, forward, False):
        writer.writerow([case, *original, *swapped[case]])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Compare two validated runs with baseline and candidate swapped.")
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    compare(args.first, args.second, sys.stdout)
