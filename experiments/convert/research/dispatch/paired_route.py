"""Join two frozen paired layouts to the audited roots event partition."""

import argparse
import csv
import io
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
LAB = HERE.parents[2]
RESEARCH = LAB / "convert/research"
sys.path.insert(0, str(RESEARCH))
import inline_trace as trace
import mirror
import route
from route import check


def bind(root, summary, build, role, cases):
    receipt = json.loads((root / "receipt.json").read_bytes())
    source = receipt["source"]
    check(trace.sha(trace.encoded(receipt)) == summary["receipt"]
          and trace.sha(trace.encoded(source)) == summary["source"], "wrong receipt")
    saved = {p[4:]: h for p, h in source.items() if p.startswith("src/")}
    check(saved == build["source"][role] and source["Cargo.lock"] == build["lock"], f"{role} differs")
    check(source[trace.MANIFEST] == route.MANIFEST and
          {p: h for p, h in receipt["files"].items() if p.startswith("cases/")} == cases, "wrong cases")


def review(args):
    computed = io.StringIO()
    mirror.compare(args.ab, args.ba, computed)
    check(computed.getvalue() == args.mirror.read_text(encoding="utf-8-sig"), "mirror differs")
    build, plan, memory = mirror.identity(args.ab, False)
    check("real_forward" in plan["cases"], "missing whole panel")
    print(plan["pairs"], "pairs per process per case", file=sys.stderr)
    for folder in (args.ab, args.ba):
        for path in sorted(folder.glob("[ab][ab][0-9]*.json")):
            row = json.loads(path.read_bytes())
            loads = [row["pre"], *row["samples"]]
            if row["cpu"] is not None:
                loads.append(row["cpu"])
            check(type(row["valid"]) is bool and all(type(v) in (int, float) and 0 <= v <= 100 for v in loads)
                  and (not row["valid"] or row["samples"]), path)
            print(folder.name, path.stem, "accepted" if row["valid"] else "excluded", file=sys.stderr)

    manifest = list(route.rows(RESEARCH / "documents.tsv", route.MANIFEST))
    cases, inputs, groups = {}, {}, {}
    for row in manifest:
        k = row["id"]
        cases[f"cases/{k}.md"] = row["sha256"].lower()
        if not row["error"]:
            cases[f"cases/{k}.h1"] = row["h1"].lower()
            inputs[f"real_forward.md/{k}.md"] = row["sha256"].lower()
            inputs[f"real_reverse.html/{k}.html"] = row["h1"].lower()
            groups[k] = "outside"
            if k in plan["cases"]:
                check(memory[k, False]["bytes"] == row["bytes"], k)
    check(int(memory["real_forward", False]["bytes"]) ==
          sum(int(row["bytes"]) for row in manifest if not row["error"]), "whole input size")
    check({p: h for p, h in build["source"]["inputs"].items()
           if p.startswith(("real_forward.md/", "real_reverse.html/"))} == inputs, "paired inputs")
    root = RESEARCH / "results/inline"
    bind(root, json.loads(route.read(root / "summary.json", route.BASE)), build, "baseline", cases)
    split = args.trace if args.trace.resolve() != args.roots.resolve() else None
    summary = json.loads(route.read(args.trace / "summary.json", route.SPLIT if split else route.ROOTS))
    bind(args.trace, summary, build, "candidate", cases)
    for name, digest in summary["tables"].items():
        folder = args.roots if name != "handoff.tsv" else args.trace
        check(trace.sha((folder / name).read_bytes()) == digest, name)
    result = route.analyze(SimpleNamespace(experiments=LAB, roots=args.roots, split=split))
    for key, details in result["documents"].items():
        if key in groups:
            group, = [g for g in ("full", "partial", "immediate") if details.get(g)]
            groups[key] = group

    totals = defaultdict(Counter)
    computed.seek(0)
    for case, row in zip(plan["cases"], csv.DictReader(computed), strict=True):
        check(row["case"] == case, "case order")
        group = groups[case] if case.isdecimal() else "whole" if case == "real_forward" else "synthetic"
        a, b = float(row["median"]), float(row["swapped_median"])
        outcome = "lower" if max(a, b) < 1 else "higher" if min(a, b) > 1 else "tie" if 1 in (a, b) else "flip"
        totals[group][outcome] += 1
        print(case, group, outcome, a, b, sep="\t")
    print("panel", json.dumps(totals, sort_keys=True), file=sys.stderr)
    print("all successful", dict(Counter(groups.values())), file=sys.stderr)
    print("not individually timed", sorted(groups.keys() - set(plan["cases"])), file=sys.stderr)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("ab", "ba", "mirror", "roots", "trace"):
        cli.add_argument(name, type=Path)
    review(cli.parse_args())
