import argparse
import csv
import json
import os
import platform
import subprocess
import sys
import time
from collections import defaultdict, deque
from datetime import datetime, timezone
from pathlib import Path

import machine
from adapter import ENGINES, PARSERS, HERE, WORK, command, digest, start

WARM_NS = 150_000_000
BATCH_NS = 3_000_000
BATCHES = 21
SINGLES = 51
PRE_LIMIT = 42
STOP_LIMIT = 65


def build_id(engines):
    files = set(HERE / name for name in ("adapter.py", "bench.py", "machine.py"))
    for engine in engines:
        files.update(Path(arg) for arg in command(engine) if arg != "node")
    config = {
        "system": platform.platform(),
        "cpu": platform.processor(),
        "python": sys.version,
        "engines": engines,
        "threads": os.cpu_count(),
    }
    entries = {"marked": "lib/marked.esm.js", "markdown-it": "dist/markdown-it.mjs"}
    scripts = [engine for engine in engines if engine in entries]
    if scripts:
        files.add(HERE / "pnpm-lock.yaml")
        for engine in scripts:
            files.add(HERE / "node_modules" / engine / entries[engine])
        config["node"] = subprocess.check_output(["node", "-v"], text=True).strip()
        config["node_options"] = digest(os.environ.get("NODE_OPTIONS", "").encode())
    config["files"] = {path.name: digest(path.read_bytes()) for path in sorted(files)}
    return config


def session_id(config):
    return digest(json.dumps(config, sort_keys=True, separators=(",", ":")).encode())


def sample_valid(record):
    loads = record["pre_cpu"], record["cpu"], record["max_phase_cpu"]
    if not all(type(v) in (int, float) and 0 <= v <= 100 for v in loads):
        raise ValueError("invalid CPU sample")
    elapsed, active = record["wall_ns"], record["process_ns"]
    if type(elapsed) is not int or type(active) is not int or elapsed <= 0 or active < 0:
        raise ValueError("invalid process time")
    return loads[0] <= PRE_LIMIT and loads[1] <= 45 and loads[2] <= 55 and active >= 0.75 * elapsed


def batches(runner):
    n = 1
    warm = 0
    while warm < WARM_NS:
        elapsed = runner.batch(n)
        warm += elapsed
        n = min(n * 8, max(1, round(n * BATCH_NS / elapsed)))
    return n


def measure(row, inputs):
    path = inputs / f"{row['case']}.md"
    source = path.read_bytes()
    if len(source) != int(row["bytes"]) or digest(source) != row["input_sha256"]:
        raise ValueError(f"input changed: {path}")
    if row["engine"] in PARSERS:
        with start(row["engine"].removesuffix("-parse"), path) as rendered:
            if rendered.error or digest(rendered.html) != row["expected"] or len(rendered.html) != int(row["out"]):
                raise RuntimeError(f"{row['engine']}: HTML changed on {path.name}")
    expected = digest(row["structure"].encode("ascii")) if row.get("structure") else row["expected"]
    with start(row["engine"], path) as runner:
        if runner.error or digest(runner.html) != expected or (
            row["engine"] not in PARSERS and len(runner.html) != int(row["out"])
        ):
            raise RuntimeError(f"{row['engine']}: unexpected output on {path.name}")
        before, cpu_before = machine.process_clock(runner.proc.pid)
        first = machine.counter()
        n = batches(runner)
        warmed = machine.counter()
        times = [runner.batch(n) for _ in range(BATCHES)]
        singles = [runner.batch(1) for _ in range(SINGLES)]
        last = machine.counter()
        after, cpu_after = machine.process_clock(runner.proc.pid)
        if not (first[0] <= warmed[0] <= last[0] and first[1] <= warmed[1] <= last[1]):
            raise RuntimeError("CPU counter moved backwards")
        if first[1] == warmed[1] or warmed[1] == last[1]:
            return None
        load = machine.busy(first, last)
        peak = max(machine.busy(first, warmed), machine.busy(warmed, last))
        return {
            "wall_ns": after - before, "process_ns": cpu_after - cpu_before,
            "cpu": load, "max_phase_cpu": peak,
            "repeat": n, "batches_ns": times, "single_ns": singles,
            **machine.process_memory(runner.proc.pid),
        }


def jobs(folder, cases, engines, rounds):
    by_case = defaultdict(dict)
    with (folder / "checks.csv").open(encoding="utf-8") as file:
        for row in csv.DictReader(file):
            if row["group"] in ("common", "document", "scale"):
                rows = by_case[row["case"]]
                if row["engine"] in rows:
                    raise ValueError(f"duplicate {row['case']} {row['engine']}")
                rows[row["engine"]] = row
    if not by_case or cases and set(cases) - by_case.keys():
        raise ValueError("unknown case or empty selection")
    for name, rows in by_case.items():
        if any(e not in rows or rows[e]["status"] != "exact" or rows[e]["error"]
               or rows[e]["expected"] != rows[e]["actual"]
               or (e in PARSERS) != bool(rows[e].get("structure")) for e in engines):
            raise ValueError(f"{name}: exact HTML required")
        if len({(r["input_sha256"], r["expected"], r["bytes"], r["out"], r.get("structure"))
                for r in (rows[e] for e in engines)}) != 1:
            raise ValueError(f"{name}: inconsistent input or reference")
    positions = {name: i for i, name in enumerate(by_case)}
    for iteration in range(rounds):
        names = [name for name in by_case if not cases or name in cases]
        if iteration % 2:
            names.reverse()
        for name in names:
            shift = (positions[name] + iteration // 2) % len(engines)
            order = engines[shift:] + engines[:shift]
            if iteration % 2:
                order = order[::-1]
            for engine in order:
                yield iteration, by_case[name][engine]


def records(path):
    if path.exists():
        with path.open(encoding="utf-8") as file:
            for number, line in enumerate(file, 1):
                if not line.endswith("\n"):
                    raise ValueError(f"{path}:{number}: interrupted JSONL record, inspect before resuming")
                yield json.loads(line)


def schedule(folder, config):
    engines = config["engines"]
    if not engines or len(set(engines)) != len(engines) or config["rounds"] < 1:
        raise ValueError("invalid session plan")
    if config["checks"] != digest((folder / "checks.csv").read_bytes()):
        raise ValueError("checks changed, use a new folder")
    return {(i, row["case"], row["engine"]): row for i, row in jobs(folder, None, engines, config["rounds"])}


def checked_records(folder, config, expected):
    session = session_id(config)
    order = defaultdict(deque)
    for key in expected:
        order[key[1]].append(key)
    for record in records(folder / "samples.jsonl"):
        key = record["round"], record["case"], record["engine"]
        remaining = order[key[1]]
        if type(key[0]) is not int or not remaining or remaining[0] != key:
            raise ValueError(f"unexpected sample order for {key}")
        row = expected[key]
        if (
            record.get("session") != session or record["core"] != config["core"] or record["checks"] != config["checks"]
            or int(row["bytes"]) != record["bytes"] or int(row["out"]) != record["out"]
            or type(record["repeat"]) is not int or record["repeat"] <= 0
            or len(record["batches_ns"]) != BATCHES or len(record["single_ns"]) != SINGLES
            or not all(type(t) is int and t > 0 for t in record["batches_ns"] + record["single_ns"])
            or record["valid"] is not sample_valid(record)
        ):
            raise ValueError(f"inconsistent session for {key}")
        if record["valid"]:
            remaining.popleft()
        yield key, record


def preflight(wait):
    pre = machine.load(0.25)
    deadline = time.monotonic() + wait
    while PRE_LIMIT < pre <= STOP_LIMIT and time.monotonic() < deadline:
        pre = machine.load(0.6)
    return pre


def run(args):
    folder = args.folder.resolve()
    raw = folder / "samples.jsonl"
    checks = digest((folder / "checks.csv").read_bytes())
    config = dict(build_id(args.engines), rounds=args.rounds, checks=checks, core=args.core)
    expected = schedule(folder, config)
    if args.cases and set(args.cases) - {key[1] for key in expected}:
        raise ValueError("unknown case")
    session = session_id(config)
    manifest = folder / "build.json"
    if manifest.is_file():
        if json.loads(manifest.read_text(encoding="utf-8")) != config:
            raise RuntimeError("build or session plan changed, use a new folder")
    elif raw.exists():
        raise RuntimeError("missing build record, use a new folder")
    else:
        staged = manifest.with_suffix(".json.part")
        staged.write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")
        staged.replace(manifest)
    done = {key for key, record in checked_records(folder, config, expected) if record["valid"]}
    selected = [key for key in expected if not args.cases or key[1] in args.cases]
    pending = deque(key for key in selected if key not in done)
    with raw.open("a", encoding="utf-8", newline="\n") as file:
        count = 0
        retry = False
        while pending and (args.limit is None or count < args.limit):
            key = pending[0]
            row = expected[key]
            pre = preflight(args.wait)
            if pre > PRE_LIMIT:
                print("deferred", *key, pre, flush=True)
                break
            result = measure(row, folder / "inputs")
            if result is None:
                print("deferred", *key, "CPU sample too short", flush=True)
                break
            entry = {
                "utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
                "session": session, "checks": checks, "core": args.core, "round": key[0],
                "case": row["case"], "engine": row["engine"], "bytes": int(row["bytes"]),
                "out": int(row["out"]), "pre_cpu": pre, **result,
            }
            entry["valid"] = sample_valid(entry)
            print(json.dumps(entry, separators=(",", ":"), allow_nan=False), file=file, flush=True)
            count += 1
            print(*key, entry["cpu"], "ok" if entry["valid"] else "excluded", flush=True)
            if entry["valid"]:
                pending.popleft()
                retry = False
            elif retry or not args.wait or max(entry["cpu"], entry["max_phase_cpu"]) > STOP_LIMIT:
                break
            else:
                retry = True
    print(f"{len(selected) - len(pending)}/{len(selected)} accepted, {len(pending)} pending")
    return len(pending)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", type=Path, default=WORK / "run")
    parser.add_argument("--cases", nargs="+")
    parser.add_argument("--engines", nargs="+", choices=ENGINES + PARSERS)
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--core", type=int, default=(os.cpu_count() or 1) - 1)
    parser.add_argument("--limit", type=int)
    parser.add_argument("--wait", type=int, default=0, help="seconds to sample load before deferring a session")
    args = parser.parse_args()
    if args.engines is None:
        with (args.folder / "checks.csv").open(encoding="utf-8") as checks:
            args.engines = list(dict.fromkeys(r["engine"] for r in csv.DictReader(checks)))
    if args.rounds <= 0 or len(args.engines) != len(set(args.engines)):
        parser.error("positive rounds and distinct engines required")
    if args.wait < 0 or args.limit is not None and args.limit <= 0:
        parser.error("expected a nonnegative wait and positive limit")
    machine.isolate(args.core)
    run(args)
