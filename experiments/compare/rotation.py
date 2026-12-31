import argparse
import json
from datetime import datetime, timezone
from pathlib import Path
from statistics import median

import adapter
import compare_builds
import paired_docs
import provenance
from browser.audit import load, require
from turns import SIDES, check_turns


ARCHIVE = adapter.HERE / "results/rotation"
ENGINES = ["blunt", "pulldown", "md4c"]
ROUNDS = 6


def change(a, b):
    ratio = median(b) / median(a)
    direction = "lower" if max(b) < min(a) else "higher" if min(b) > max(a) else "overlap"
    omit = [median(b[:i] + b[i + 1:]) / median(a[:i] + a[i + 1:]) for i in range(ROUNDS)]
    return dict(ratio=ratio, time_drop_pct=100 * (1 - ratio), throughput_gain_pct=100 * (1 / ratio - 1),
                direction=direction, round_ratios=[y / x for x, y in zip(a, b, strict=True)],
                ab_ratio=median(b[::2]) / median(a[::2]), ba_ratio=median(b[1::2]) / median(a[1::2]),
                omit_one_range=[min(omit), max(omit)])


def metrics(row):
    fields = ("median_ns", "mib_s", "single_p50_ns", "single_p95_ns", "peak_working_set",
              "private_bytes", "excluded", "cpu_pct", "min_process_pct", "max_phase_cpu_pct")
    times = row["round_ns"]
    return dict(range_ns=[min(times), max(times)], round_ns=list(times), **{k: row[k] for k in fields})


def compare_case(a, b):
    result = {}
    for engine in ENGINES:
        old, new = a[engine], b[engine]
        result[engine] = dict(before=metrics(old), after=metrics(new),
                              **change(old["round_ns"], new["round_ns"]))
    for side, rows in zip(SIDES, (a, b), strict=True):
        anchor = median(rows["blunt"]["round_ns"])
        result["blunt"][side]["ratio_to"] = {e: anchor / median(rows[e]["round_ns"]) for e in ENGINES[1:]}
    return result


def receipt(folder):
    path = folder / "source.json"
    source = load(path)
    checksum = source.pop("checksum")
    require(source["schema"] == 1 and source["state"] == "complete"
            and adapter.digest(provenance.stamp(source)) == checksum, f"{folder}: invalid source manifest")
    start, end = (datetime.fromisoformat(source[k]) for k in ("started_at", "finished_at"))
    require(start.tzinfo == end.tzinfo == timezone.utc and start <= end, f"{folder}: invalid build interval")
    provenance.check_run(folder, source["artifacts"], end)
    return source, end


def review(root, *, verify_files=False):
    docs, sha = paired_docs.coverage(adapter.HERE / "results/coverage")
    meta, _ = paired_docs.plan(docs, sha, "all")
    ids = meta["ids"]
    spec = load(root / "driver.json")
    driver = adapter.digest((root / "alternate.py").read_bytes())
    require(type(spec["core"]) is int and type(spec["rounds"]) is int and
            spec == dict(sha=sha, compare=driver, core=10, rounds=ROUNDS, engines=ENGINES,
                         documents=ids, checks=meta["checks"]), "rotation plan changed")
    configs = [load(root / s / "build.json") for s in SIDES]
    builds = compare_builds.builds(*configs)
    require(builds["changed_files"] == [adapter.RUST.name] and builds["controls"] == ["md4c"]
            and not builds["changed_runtime"], "expected a Rust change and identical MD4C")
    for side, config in zip(SIDES, configs, strict=True):
        require(config["checks"] == meta["checks"] and config["core"] == spec["core"]
                and config["engines"] == ENGINES and type(config["rounds"]) is int
                and config["rounds"] == ROUNDS, f"{side}: session plan changed")
        if verify_files:
            paired_docs.check_files(root / side, docs, ids)

    sources, finished = zip(*(receipt(root / s) for s in SIDES), strict=True)
    require(all(sources[0]["tools"][k] == sources[1]["tools"][k] for k in ("rustc", "cargo", "env")),
            "native toolchain changed")
    count = len(ids) * len(ENGINES)
    check_turns(root, ROUNDS, count, max(finished))
    result = dict(plan=spec, files_verified=verify_files, builds=builds,
                  turns_sha256=adapter.digest((root / "turns.jsonl").read_bytes()))
    groups = []
    for side, config, source in zip(SIDES, configs, sources, strict=True):
        folder = root / side
        rows, identity = compare_builds.archive(folder, config, rounds=ROUNDS)
        total = sum(r["rounds"] for group in rows.values() for r in group.values())
        require(total == count * ROUNDS and list(rows) == [f"doc_{k}" for k in ids], "incomplete cohort")
        result[side] = dict(**identity, accepted=total, base_commit=source["base_commit"],
                            source_sha256=adapter.digest((folder / "source.json").read_bytes()),
                            rust=config["files"][adapter.RUST.name], md4c=config["files"]["md4c.exe"])
        groups.append(rows)
    a, b = groups
    result["cases"] = {name: compare_case(a[name], b[name]) for name in a}
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("root", nargs="?", type=Path, default=ARCHIVE)
    cli.add_argument("--verify-files", action="store_true")
    args = cli.parse_args()
    print(json.dumps(review(args.root, verify_files=args.verify_files), indent=2, allow_nan=False))
