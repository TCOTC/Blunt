import argparse
import csv
import importlib.util
import json
import sys
from contextlib import ExitStack
from datetime import datetime, timezone
from pathlib import Path
from statistics import median
from time import perf_counter_ns
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
COMPARE = HERE.parents[3] / "experiments/compare"
sys.path.insert(0, str(COMPARE))
import adapter
import bench
import machine

CASES = ("doc_033", "doc_002", "doc_062")
SIDES = {"A": "before", "B": "after"}
REJECT = HERE.parent / "run1/cases/050.md"
ROUNDS = 6
MIN_TIMED_NS = 250_000_000
CLOCK_MARGIN_NS = 200


def check(condition, message):
    if not condition:
        raise ValueError(message)


def prepare(rotation):
    receipt = (rotation / "review.json").read_bytes()
    review = json.loads(receipt)
    plan = review["plan"]
    check(review["files_verified"] is True and plan["rounds"] == ROUNDS, "rotation not verified")
    host = bench.build_id([])
    drivers = host.pop("files")
    host.pop("engines")
    host["core"] = plan["core"]
    adapters, cases = {}, {}
    for label, name in SIDES.items():
        folder = rotation / name
        build = json.loads((folder / "build.json").read_bytes())
        source = (folder / "source.json").read_bytes()
        ref = review[name]
        check(bench.session_id(build) == ref["session"] and adapter.digest(source) == ref["source_sha256"],
              f"{name} session")
        check(all(build[k] == v for k, v in host.items()), f"{name} host")
        check(all(build["files"][k] == v for k, v in drivers.items()), f"{name} drivers")
        check(build["checks"] == plan["checks"] == adapter.digest((folder / "checks.csv").read_bytes()),
              f"{name} checks")
        exe = folder / adapter.RUST.relative_to(adapter.ROOT)
        check(adapter.digest(exe.read_bytes()) == build["files"][exe.name] == ref["rust"]
              == json.loads(source)["artifacts"][exe.name], f"{name} executable")
        spec = importlib.util.spec_from_file_location(name, COMPARE / "adapter.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        module.RUST = exe
        adapters[label] = module
        for _, row in bench.jobs(folder, CASES, ["blunt"], 1):
            case = row["case"]
            path = folder / "inputs" / f"{case}.md"
            data, html = path.read_bytes(), path.with_suffix(".html").read_bytes()
            check(len(data) == int(row["bytes"]) and adapter.digest(data) == row["input_sha256"], case)
            check(len(html) == int(row["out"]) and adapter.digest(html) == row["expected"], case)
            check(cases.setdefault(case, (data, html)) == (data, html), f"{case} mismatch")
    with (COMPARE.parent / "convert/research/documents.tsv").open(encoding="utf-8", newline="") as f:
        reject, = [r for r in csv.DictReader(f, delimiter="\t") if r["id"] == "050"]
    data = REJECT.read_bytes()
    check(reject["stage"] == "h1" and reject["error"] == "Destination" and len(data) == int(reject["bytes"])
          and adapter.digest(data) == reject["sha256"].lower(), "050 check")
    meta = dict(driver=adapter.digest(Path(__file__).read_bytes()), review=adapter.digest(receipt),
                core=plan["core"], checks=plan["checks"],
                reject=dict(case="050", bytes=len(data), input_sha256=adapter.digest(data), error=reject["error"]),
                rust={k: review[v]["rust"] for k, v in SIDES.items()})
    return adapters, cases, meta


def preview(expected):
    data, html = expected
    return dict(bytes=len(data), input_sha256=adapter.digest(data), out=len(html), expected=adapter.digest(html))


def schedule():
    for i in range(ROUNDS):
        shift = i // 2
        cases = CASES[shift:] + CASES[:shift]
        order = ("ABBABAAB" if i % 2 == 0 else "BAABABBA") * 24
        for case in (cases if i % 2 == 0 else reversed(cases)):
            yield i, case, order


def warm(runner, log):
    def batch(n):
        elapsed = runner.batch(n)
        log.append([n, elapsed])
        return elapsed
    return bench.batches(SimpleNamespace(batch=batch))


def measure(rotation, adapters, case, expected, order):
    data, html = expected
    with ExitStack() as stack:
        runners = {}
        for label in order[:2]:
            path = rotation / SIDES[label] / "inputs" / f"{case}.md"
            check(path.read_bytes() == data, f"{case} input changed")
            runner = stack.enter_context(adapters[label].start("blunt", path))
            check(not runner.error and runner.html == html, f"{label} {case} preview: {runner.error}")
            runners[label] = runner
        def clocks():
            return {k: machine.process_clock(r.proc.pid)[1] for k, r in runners.items()}

        logs, counts, batches = {}, {}, []
        timed = None
        before = clocks()
        start = perf_counter_ns()
        counters = [machine.counter()]
        for k, runner in runners.items():
            logs[k] = []
            counts[k] = warm(runner, logs[k])
            counters.append(machine.counter())
            a, b = counters[-2:]
            if b[1] <= a[1] or not 0 <= b[0] - a[0] <= b[1] - a[1] or machine.busy(a, b) > bench.STOP_LIMIT:
                break
        else:
            repeat = min(counts.values())
            timed = dict(start_ns=perf_counter_ns() - start, cpu_start=clocks())
            for k in order:
                offset = perf_counter_ns() - start
                elapsed = runners[k].batch(repeat)
                batches.append([offset, elapsed, perf_counter_ns() - start])
            timed.update(cpu_end=clocks(), end_ns=perf_counter_ns() - start)
            counters.append(machine.counter())
        wall = perf_counter_ns() - start
        after = clocks()
        return dict(warm=logs, repeat=min(counts.values()), requests=batches, counters=counters,
                    wall_ns=wall, active_ns={k: after[k] - before[k] for k in runners}, timed=timed)


def assess(record):
    order = record["order"]
    logs, batches, counters = record["warm"], record["requests"], record["counters"]
    check(list(logs) == list(order[:len(logs)]) and 1 <= len(logs) <= 2, "warm order")
    check(len(counters) == 1 + len(logs) + bool(batches), "phases")
    check(set(record["active_ns"]) == set(SIDES) and min(record["active_ns"].values()) >= 0, "clocks")
    counts = []
    for log in logs.values():
        entries = iter(log)
        def replay(n):
            count, elapsed = next(entries)
            check(count == n and type(elapsed) is int and elapsed > 0, "warm batch")
            return elapsed
        counts.append(bench.batches(SimpleNamespace(batch=replay)))
        check(next(entries, None) is None, "extra warm batch")
    check(min(counts) == record["repeat"], "repeat")
    timed = record["timed"]
    check(bool(batches) == (timed is not None), "timing boundaries")
    warm_ns = sum(ns for log in logs.values() for _, ns in log)
    warm_limit = timed["start_ns"] if timed else record["wall_ns"]
    check(warm_ns <= warm_limit + CLOCK_MARGIN_NS * sum(map(len, logs.values())), "warm envelope")
    timing = {}
    if batches:
        check(len(logs) == 2 and len(batches) == len(order), "incomplete timing")
        start, stop = timed["start_ns"], timed["end_ns"]
        check(type(start) is int and type(stop) is int and 0 <= start < stop <= record["wall_ns"],
              "timing envelope")
        a, b = timed["cpu_start"], timed["cpu_end"]
        check(set(a) == set(b) == set(SIDES), "timing clocks")
        for k in SIDES:
            check(type(a[k]) is int and type(b[k]) is int and 0 <= a[k] <= b[k]
                  and b[k] - a[k] <= record["active_ns"][k], "timing process order")
        timing = dict(timed_wall_ns=stop - start, timed_process_ns=sum(b[k] - a[k] for k in SIDES))
        end = start
        for offset, ns, finish in batches:
            check(type(offset) is int and type(finish) is int and end <= offset < finish <= stop
                  and type(ns) is int and 0 < ns <= finish - offset + CLOCK_MARGIN_NS, "batch envelope")
            end = finish
    phases = list(zip(counters, counters[1:]))
    if any(b[1] <= a[1] or not 0 <= b[0] - a[0] <= b[1] - a[1] for a, b in phases):
        return dict(valid=False, reason="counter", **timing)
    peak = max(machine.busy(a, b) for a, b in phases)
    cpu = machine.busy(counters[0], counters[-1])
    active = sum(record["active_ns"].values())
    check(batches or peak > bench.STOP_LIMIT, "missing batches")
    values = dict(cpu=cpu, max_phase_cpu=peak, process_ns=active, **timing)
    valid = bench.sample_valid(record | values)
    reason = "ok" if valid else "load" if record["pre_cpu"] > bench.PRE_LIMIT or cpu > 45 or peak > 55 else "process time"
    if valid and timing["timed_wall_ns"] < MIN_TIMED_NS:
        valid, reason = False, "short timing"
    if valid and not bench.sample_valid(record | values | dict(
            wall_ns=timing["timed_wall_ns"], process_ns=timing["timed_process_ns"])):
        valid, reason = False, "timed process time"
    return dict(valid=valid, reason=reason, **values)


def report(done, excluded):
    print(f"accepted={len(done)}/{len(CASES)*ROUNDS} excluded={excluded}", flush=True)
    if len(done) != len(CASES) * ROUNDS:
        return
    for name in CASES:
        windows = []
        for row in done:
            if row["case"] != name:
                continue
            pairs = {"ABBA": [], "BAAB": []}
            ns = [r[1] for r in row["requests"]]
            order = row["order"]
            for i in range(0, len(order), 4):
                seq = order[i:i+4]
                times = ns[i:i+4]
                a, b = (sum(t for k, t in zip(seq, times) if k == s) for s in "AB")
                pairs[seq].append(b / a)
            cost = {s: median(t for k, t in zip(order, ns) if k == s) / row["repeat"] for s in "AB"}
            windows.append(dict(first=order[0], ratio=median(pairs["ABBA"] + pairs["BAAB"]),
                                ABBA=median(pairs["ABBA"]), BAAB=median(pairs["BAAB"]),
                                ns=cost, min_batch_ns=min(ns),
                                timed_wall_ns=row["assessment"]["timed_wall_ns"],
                                timed_process_ns=row["assessment"]["timed_process_ns"]))
        ratios = [w["ratio"] for w in windows]
        print(json.dumps(dict(case=name, windows=windows, median=median(ratios),
                              by_first={s: median(w["ratio"] for w in windows if w["first"] == s)
                                        for s in "AB"}, range=[min(ratios), max(ratios)])))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("raw", type=Path)
    parser.add_argument("--rotation", type=Path, default=HERE.parents[1] / "root/rotation")
    parser.add_argument("--wait", type=int, default=0)
    parser.add_argument("--limit", type=int, default=len(CASES)*ROUNDS)
    parser.add_argument("--review", action="store_true")
    args = parser.parse_args()
    check(args.wait >= 0 and args.limit > 0, "invalid wait or limit")
    check(not args.review or args.raw.is_file(), "missing raw samples")
    check(args.raw.suffix == ".jsonl" and args.raw.parent.is_dir(), "choose a JSONL file in an existing directory")
    rotation = args.rotation.resolve()
    adapters, cases, meta = prepare(rotation)
    todo, done, excluded = list(schedule()), [], 0
    for row in bench.records(args.raw):
        check(todo and row["meta"] == meta and (row["round"], row["case"], row["order"]) == todo[0],
              "changed session or order")
        check(row["preview"] == preview(cases[row["case"]]), "preview changed")
        check(row["assessment"] == assess(row), "assessment changed")
        if row["assessment"]["valid"]:
            todo.pop(0)
            done.append(row)
        else:
            excluded += 1
    if not args.review and todo:
        machine.isolate(meta["core"])
        for attempt in range(args.limit):
            i, case, order = todo[0]
            pre = bench.preflight(args.wait)
            if pre > bench.PRE_LIMIT:
                print("deferred", case, pre, flush=True)
                break
            if attempt == 0:
                for label, module in adapters.items():
                    with module.start("blunt", REJECT) as runner:
                        check(runner.error == "Destination" and runner.html == b"", f"{label} 050")
            row = dict(meta=meta, round=i, case=case, order=order, pre_cpu=pre, preview=preview(cases[case]),
                       utc=datetime.now(timezone.utc).isoformat(timespec="milliseconds"),
                       **measure(rotation, adapters, case, cases[case], order))
            result = row["assessment"] = assess(row)
            with args.raw.open("a", encoding="utf-8", newline="\n") as file:
                print(json.dumps(row, separators=(",", ":"), allow_nan=False), file=file)
            print(i, case, result, flush=True)
            if not result["valid"]:
                excluded += 1
                break
            todo.pop(0)
            done.append(row)
            if not todo:
                break
    report(done, excluded)


if __name__ == "__main__":
    main()
