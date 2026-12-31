"""Audit the frozen f8164ef and roots tables offline, without timing or raw Markdown."""

import argparse
import csv
import hashlib
import io
import json
from collections import Counter, defaultdict
from pathlib import Path

BASE = "3aa5c6de51cc6597f0d038f8e4e9ff13f1ca31faadbe635e6e736596a3dbca7f"
ROOTS = "93adfd6596eb3e1bb300175a1601e22c2b351ab011ad9aaf68132bc93ed21901"
SPLIT = "5c2e5d30a014a524e5a06e25fc79b94a03040b346e1c0de7bbd112f7a6bc5ccf"
MANIFEST = "63de3d4c5edf3f45ad3bedc5b7dc7896ebdf1e5965ce4d12e258fc2f7d2b61c8"
COVERAGE = "9bd15926e0b840382eb0f9de144134bb91fa9ebf176e092abff9f082c304700a"


def check(ok, context):
    if not ok:
        raise ValueError(context)


def read(path, digest):
    data = path.read_bytes().replace(b"\r\n", b"\n")
    check(hashlib.sha256(data).hexdigest() == digest, path)
    return data.decode()


def rows(path, digest, delimiter="\t"):
    return csv.DictReader(io.StringIO(read(path, digest)), delimiter=delimiter)


def table(path, sha):
    return [{k: int(v) if k != "id" and v.isdigit() else v for k, v in row.items()} for row in rows(path, sha)]


def load(folder, digest):
    summary = json.loads(read(folder / "summary.json", digest))
    tables = {name: table(folder / name, sha) for name, sha in summary["tables"].items()}
    docs = {d["id"]: d for d in tables["documents.tsv"]}
    first = {p["id"]: p for p in tables["passes.tsv"] if p["attempt"] == 1}
    roots = defaultdict(list)
    for r in tables.get("roots.tsv", []):
        roots[r["id"]].append(r)
    return docs, first, roots


def handoffs(args, docs):
    digests = json.loads(read(args.split / "summary.json", SPLIT))["tables"]
    extra = digests.pop("handoff.tsv")
    check(digests == json.loads(read(args.roots / "summary.json", ROOTS))["tables"], "different routes")
    data = table(args.split / "handoff.tsv", extra)
    check([r["id"] for r in data] == list(docs), "handoff order")
    for h in data:
        key = h["id"]
        d = docs[key]
        pre, post = h["pre_render"], h["post_render"]
        discard = h["post_discard"]
        check(pre == bool(d["direct"]) and post + discard == bool(d["routed"]), key)
        check(discard == bool(h["pre_destination"] and d["routed"]), key)
        check(h["pre_input"] + h["pre_dropped"] == d["direct"], key)
        check(h["post_input"] + h["post_dropped"] == d["resolved"], key)
        check((not h["pre_dropped"] or h["pre_destination"]) and (not discard or not h["post_input"]), key)
        check(not h["post_dropped"] or discard or h["post_destination"], key)
        check(h["pre_destination"] == (key == "050") and not h["post_destination"], key)
        budget = max(d["generic_bytes"], 100000)
        check(h["pre_budget"] == (budget if pre else ""), key)
        if pre:
            check(0 < h["pre_remaining"] <= budget, key)
            budget = h["pre_remaining"]
        check(h["post_budget"] == (budget if post or discard else ""), key)
    return {h["id"]: h for h in data}


def audit(d, roots):
    key = d["id"]
    end, start, risk = d["main_bytes"], d["restart_at"], d["first_risk"]
    check(d["restart"] == 1 and start <= risk <= end, key)
    counts = Counter()
    searched = min(risk + 1, end) - start
    for r in roots:
        a, b = r["start"], r["end"]
        check(r["ordinal"] == counts["native"] + 1 and start <= a <= b <= end, key)
        check(r["events"] > 0 and not (r["outside"] or r["beyond"]), key)
        if r["route"] == "direct":
            check(not counts["routed"] and r["risk_before"] == risk, key)
            counts["roots_passed"] += 1
            counts["root_bytes"] += b - a
            if r["shape"] == "raw_code":
                counts["code_roots"] += 1
                counts["code_bytes"] += b - a
                if a <= risk < b:
                    risk = r["risk_after"]
                    check(b <= risk <= end, key)
                    searched += min(risk + 1, end) - b
                    counts["advanced"] += 1
            check(b <= risk == r["risk_after"], key)
        else:
            check(r["route"] == "routed" and r["risk_before"] == r["risk_after"] == "", key)
            if not counts["routed"]:
                check((a, b, risk) == (d["switch_at"], d["switch_end"], d["switch_risk"]), key)
                check(risk < b and not (r["shape"] == "raw_code" and a <= risk), key)
        counts["native"] += r["events"]
        counts[r["route"]] += r["events"]
    fields = "native direct routed roots_passed root_bytes code_roots code_bytes advanced".split()
    check(all(counts[f] == d[f] for f in fields) and not (d["outside_root"] or d["beyond_limit"]), key)
    check(d["no_resolve"] == (not counts["routed"]) and d["through_eof"] == (end if d["no_resolve"] else ""), key)
    return searched


def analyze(args):
    lab = args.experiments
    research = lab / "convert/research"
    before, first, _ = load(research / "results/inline", BASE)
    after, last, roots = load(args.roots, ROOTS)
    split = handoffs(args, after) if args.split else {}
    manifest = {r["id"]: r for r in rows(research / "documents.tsv", MANIFEST)}
    check(list(before) == list(after) == [*manifest, "hidden", "literal", "prefix"], "case order")
    exact = defaultdict(set)
    for row in rows(lab / "compare/results/coverage/coverage.csv", COVERAGE, ","):
        ref = manifest[row["id"]]
        check(row["input_sha256"] == ref["sha256"].lower(), row["id"])
        if row["h1_match"] == "True" and row["actual_sha256"] == ref["h1"].lower():
            exact[row["id"]].add(row["engine"])
    totals = defaultdict(Counter)
    details = {}
    for key, d in after.items():
        old = before[key]
        check(all(old[f] == d[f] for f in old if f not in ("event", "label", "decoration", "paired", "pass")), key)
        searched = audit(d, roots[key]) if d["restart"] else 0
        if d["group"] == "control":
            check(all(old[f] == d[f] for f in old) and first.get(key) == last.get(key), key)
            continue
        ref = manifest[key]
        check((d["status"], d["size"]) == (ref["error"] or "ok", int(ref["bytes"])), key)
        check(d["pass"] == d["paired"] == int(bool(d["routed"])) == int(key in last), key)
        check(old["event"] == d["native"] and d["event"] == d["first_event"] == d["routed"], key)
        check(all(old[f] - d[f] == d["direct"] for f in ("event", "label", "decoration")), key)
        stats = Counter(documents=1, main_bytes=d["main_bytes"], searches=d["restart"] + d["advanced"],
                        searched=searched, direct=d["direct"], native=d["native"], switches=d["pass"])
        if d["restart"]:
            route = "full" if d["no_resolve"] else "partial" if d["direct"] else "immediate"
            stats[route] += 1
            for which, p in (("before", first[key]), ("after", last.get(key, Counter()))):
                stats[which + "_calls"] = p["text"] + p["code"]
                stats[which + "_span"] = p["text_bytes"] + p["code_bytes"]
            stats["saved_calls"] = stats["before_calls"] - stats["after_calls"]
            stats["saved_span"] = stats["before_span"] - stats["after_span"]
            details[key] = dict(stats, restart=d["restart_at"], risk=d["first_risk"], switch=d["switch_at"],
                                advanced=d["advanced"], resolved=d["resolved"])
            if split:
                h = split[key]
                details[key]["handoff"] = h
                stats.update({k: h[k] for k in h if k.endswith(("_render", "_input", "_dropped", "_discard"))})
        totals[d["status"]].update(stats)
        if {"blunt", "pulldown"} <= exact[key]:
            totals["exact"].update(stats)
    check(after["prefix"]["prefix_error"] and after["hidden"]["retry"] and after["050"]["no_resolve"], "controls")
    return dict(totals=totals, documents=details)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", type=Path)
    parser.add_argument("--split", type=Path, help="split summary.json and handoff.tsv only")
    parser.add_argument("--experiments", type=Path, default=Path("experiments"))
    print(json.dumps(analyze(parser.parse_args()), indent=2))
