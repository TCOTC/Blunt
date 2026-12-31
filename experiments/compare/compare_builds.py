import argparse
import json
import re
import sys
from collections import defaultdict
from contextlib import redirect_stdout
from pathlib import Path
from statistics import median

import adapter
import bench
import contrast
import report

HOST = ("system", "cpu", "threads", "core", "python")
DRIVER = {"adapter.py", "bench.py", "machine.py"}
JS = {"marked": "marked.esm.js", "markdown-it": "markdown-it.mjs"}


def sha(value):
    if not isinstance(value, str) or not re.fullmatch("[0-9a-f]{64}", value):
        raise ValueError("missing or malformed SHA-256")
    return value


def dependencies(engine):
    names = {Path(arg).name for arg in adapter.command(engine) if arg != "node"}
    if engine in JS:
        names.update(("pnpm-lock.yaml", JS[engine]))
    return names


def builds(old, new):
    engines = old["engines"]
    if set(engines) != set(new["engines"]):
        raise ValueError("engine set changed")
    if engines != new["engines"]:
        raise ValueError("engine order changed")
    if not ({"blunt"} < set(engines) <= set(adapter.ENGINES)):
        raise ValueError("expected Blunt and HTML comparators")

    files = {e: dependencies(e) for e in engines}
    required = DRIVER.union(*files.values())
    for config in (old, new):
        if not all(config.get(k) for k in ("system", "cpu", "python")) or not (
            type(config["core"]) is int and type(config["threads"]) is int
            and 0 <= config["core"] < config["threads"]
        ):
            raise ValueError("missing host metadata")
        if not required <= config["files"].keys():
            raise ValueError("incomplete build fingerprints")
        for digest in config["files"].values():
            sha(digest)
        if JS.keys() & files.keys():
            sha(config["node_options"])
            if not config.get("node"):
                raise ValueError("missing Node version")

    for key in HOST:
        if old[key] != new[key]:
            raise ValueError(f"host or driver environment changed: {key}")
    changed = {k for k in old["files"].keys() | new["files"].keys()
               if old["files"].get(k) != new["files"].get(k)}
    if changed & DRIVER or changed - required:
        raise ValueError(f"driver or unassigned file changed: {sorted(changed)}")
    runtime = [k for k in ("node", "node_options") if old.get(k) != new.get(k)]
    modified = [e for e in engines if files[e] & changed or (e in JS and runtime)]
    controls = [e for e in engines if e != "blunt" and e not in modified]
    return dict(host={k: old[k] for k in HOST}, physical_host="unverified", engines=engines,
                changed_files=sorted(changed), changed_runtime=runtime,
                changed_engines=modified, controls=controls, checks_changed=old["checks"] != new["checks"])


def archive(folder, config, *, rounds=2):
    with redirect_stdout(sys.stderr):
        rows = report.summary(folder, rounds, allow_partial=False, include_rounds=True)
    plan = bench.schedule(folder, config)
    pending = iter(plan)
    current = next(pending, None)
    path = folder / "samples.jsonl"
    for record in bench.records(path):
        if current != (record["round"], record["case"], record["engine"]):
            raise ValueError(f"{folder}: global sample order differs at {current}")
        if record["valid"]:
            current = next(pending, None)
    if current is not None:
        raise ValueError(f"{folder}: incomplete order")

    cases = defaultdict(dict)
    for row in rows:
        name, engine = row["case"], row["engine"]
        item = plan[0, name, engine]
        if row["group"] not in ("common", "document") or row["group"] != plan[0, name, "blunt"]["group"]:
            raise ValueError(f"{name}: inconsistent or unsupported group")
        cases[name][engine] = dict(row, source=sha(item["input_sha256"]), html=sha(item["expected"]))
    identity = dict(session=bench.session_id(config), samples=adapter.digest(path.read_bytes()),
                    excluded=sum(row["excluded"] for row in rows))
    return cases, identity


def snapshot(rows):
    anchor = rows["blunt"]
    peers = {e: r["round_ns"] for e, r in rows.items() if e != "blunt"}
    best = contrast.fastest(peers)
    return dict(median_ns=anchor["median_ns"], round_ns=[round(t, 3) for t in anchor["round_ns"]],
                p95_ns=anchor["single_p95_ns"], excluded=anchor["excluded"], fastest=best,
                fastest_ns=round(median(peers[best[0]]), 3),
                round_fastest=[contrast.fastest(peers, i) for i in range(2)])


def compare_case(before, after, controls):
    a, b = before["blunt"], after["blunt"]
    for field in ("group", "bytes", "source", "out", "html"):
        if a[field] != b[field]:
            raise ValueError(f"{a['case']}: changed {field}")
    drift = {e: round(median(after[e]["round_ns"]) / median(before[e]["round_ns"]), 6)
             for e in controls}
    old, new = snapshot(before), snapshot(after)
    return dict(case=a["case"], group=a["group"], bytes=a["bytes"], out=a["out"],
                input_sha256=a["source"], html_sha256=a["html"],
                before=old, after=new, fastest_changed=old["fastest"] != new["fastest"],
                blunt=contrast.ratios(b["round_ns"], a["round_ns"]),
                p95_ratio=round(b["single_p95_ns"] / a["single_p95_ns"], 6),
                control_ratios=drift, control_range=[min(drift.values()), max(drift.values())] if drift else None)


def compare(before, after):
    old, new = [json.loads((folder / "build.json").read_text(encoding="utf-8")) for folder in (before, after)]
    result = builds(old, new)
    first, result["before"] = archive(before, old)
    last, result["after"] = archive(after, new)
    if not first or first.keys() != last.keys():
        raise ValueError("coverage changed or empty")
    if list(first) != list(last):
        raise ValueError("case order changed")
    if result["before"]["samples"] == result["after"]["samples"]:
        raise ValueError("identical sample archive")
    result["cases"] = [compare_case(first[k], last[k], result["controls"]) for k in first]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.before, args.after), indent=2, allow_nan=False))
