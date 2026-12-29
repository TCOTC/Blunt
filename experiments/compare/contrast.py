import argparse
import csv
import sys
from collections import Counter, defaultdict
from contextlib import redirect_stdout
from itertools import pairwise
from pathlib import Path
from statistics import median

import report
from adapter import ENGINES, PARSERS


def pattern(case, group):
    if group == "document":
        return "document"
    if group == "scale":
        return "varying_ids" if case.startswith(("scale_refs_", "scale_first_")) else "repeated_syntax"
    if case in {"plain", "bilingual", "inline_code", "inline_tags", "lists_quotes"}:
        return "repeated_unit"
    if case in {"headings", "links", "mixed"}:
        return "numbered_template"
    return {"short": "single", "references": "shared_definitions"}.get(case, "unknown")


def direction(a, b):
    if any(x == y for x, y in zip(a, b)):
        return "tie"
    if (a[0] < b[0]) != (a[1] < b[1]):
        return "reversal"
    if max(a) < min(b):
        return "lower"
    if min(a) > max(b):
        return "higher"
    return "overlap"


def ratios(a, b):
    return {
        "ratio": round(median(a) / median(b), 6),
        "round1": round(a[0] / b[0], 6),
        "round2": round(a[1] / b[1], 6),
        "direction": direction(a, b),
    }


def fastest(times, index=None):
    scores = {e: median(pair) if index is None else pair[index] for e, pair in times.items()}
    best = min(scores.values())
    return sorted(e for e, value in scores.items() if value == best)


def comparisons(cases, mode):
    anchor = "blunt" if mode == "html" else "pulldown-parse"
    for case, rows in cases.items():
        ref = rows[anchor]
        a = ref["round_ns"]
        others = {e: r["round_ns"] for e, r in rows.items() if e != anchor}
        leaders = fastest(others)
        first, second = fastest(others, 0), fastest(others, 1)
        stable = len(leaders) == 1 and leaders == first == second
        targets = leaders + (["pulldown"] if mode == "html" and "pulldown" not in leaders else [])
        for name in targets:
            stats = ratios(a, others[name])
            yield {
                "mode": mode, "group": ref["group"], "case": case,
                "pattern": pattern(case, ref["group"]), "bytes": ref["bytes"],
                "anchor": anchor, "other": name, "fastest_other": name in leaders,
                "anchor_ns": round(median(a), 3), "other_ns": round(median(others[name]), 3),
                **stats, "first_leader": "|".join(first), "second_leader": "|".join(second),
                "stable_pair": stats["direction"] in ("lower", "higher"),
                "stable_fastest": stable and name in leaders and stats["direction"] in ("lower", "higher"),
            }


def growth(cases, mode):
    families = defaultdict(list)
    for case, rows in cases.items():
        family, size = case.rsplit("_", 1)
        for engine, row in rows.items():
            if row["group"] != "scale" or not family.startswith("scale_"):
                raise ValueError("growth requires a scale report")
            families[family, engine].append((int(size), row))
    for (family, engine), points in families.items():
        if len(points) < 2:
            raise ValueError(f"{family} needs multiple sizes")
        for (n, small), (m, large) in pairwise(sorted(points, key=lambda p: p[0])):
            if n >= m or not 0 < small["bytes"] < large["bytes"]:
                raise ValueError(f"unexpected size sequence in {family}")
            x, y = small["round_ns"], large["round_ns"]
            factor = large["bytes"] / small["bytes"]
            yield {
                "mode": mode, "family": family, "engine": engine, "from_n": n, "to_n": m,
                "from_bytes": small["bytes"], "to_bytes": large["bytes"],
                "bytes_ratio": round(factor, 6), "time_ratio": round(median(y) / median(x), 6),
                "round1": round(y[0] / x[0], 6), "round2": round(y[1] / x[1], 6),
                "time_per_byte_ratio": round(median(y) / median(x) / factor, 6),
                "time_per_byte_direction": direction([t / large["bytes"] for t in y], [t / small["bytes"] for t in x]),
            }


def analyze(folder, *, scale=False):
    with redirect_stdout(sys.stderr):
        rows = report.summary(folder, 2, allow_partial=False, include_rounds=True)
    cases = defaultdict(dict)
    engines = {r["engine"] for r in rows}
    if engines and engines.issubset(ENGINES):
        mode = "html"
    elif engines and engines.issubset(PARSERS):
        mode = "parse"
    else:
        raise ValueError("empty or mixed modes")
    if not scale and not ({"blunt", "pulldown"} <= engines or "pulldown-parse" in engines and len(engines) > 1):
        raise ValueError("missing comparator")
    for r in rows:
        group = cases[r["case"]]
        if r["engine"] in group or r["rounds"] != 2 or len(r["round_ns"]) != 2:
            raise ValueError("expected one complete pair per engine")
        group[r["engine"]] = r
    coverage = Counter()
    for case, group in cases.items():
        if group.keys() != engines or len({(r["group"], r["bytes"]) for r in group.values()}) != 1:
            raise ValueError(f"inconsistent coverage for {case}")
        coverage[next(iter(group.values()))["group"]] += 1
    print(mode, *sorted(engines), dict(coverage), file=sys.stderr)
    return list((growth if scale else comparisons)(cases, mode))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--growth", action="store_true")
    args = parser.parse_args()
    result = analyze(args.folder, scale=args.growth)
    writer = csv.DictWriter(sys.stdout, fieldnames=result[0].keys(), lineterminator="\n")
    writer.writeheader()
    writer.writerows(result)
