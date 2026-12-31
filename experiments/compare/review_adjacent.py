"""Replay the archived adjacent windows without starting a runner or requiring Windows."""

import importlib.util
import sys
from datetime import timedelta
from types import SimpleNamespace
from unittest.mock import patch


def busy(a, b):
    return round(100 * (1 - (b[0] - a[0]) / (b[1] - a[1])), 2)


with patch.dict(sys.modules, machine=SimpleNamespace(busy=busy)):
    import adapter
    import bench
    import recover
    import rotation
    from browser.audit import load, require
    from turns import lines, utc


DRIVER = "e93e5c6bbd969d8a55575fe587bca062c6d06cae7f37786c87f86e3fec0b318c"
WINDOWS = "4681ef60a95b79f17ae57e6fef500d393d5c00955c3c070ccab201911f1512dd"


def protocol(path):
    require(adapter.digest(path.read_bytes()) == DRIVER, "archived adjacent driver changed")
    spec = importlib.util.spec_from_file_location("adjacent_snapshot", path)
    mod = importlib.util.module_from_spec(spec)
    with patch.object(sys, "path", sys.path.copy()), patch.dict(
        sys.modules, machine=SimpleNamespace(busy=busy), adapter=adapter, bench=bench
    ):
        spec.loader.exec_module(mod)
    return mod


def metadata(root, mod):
    verified = rotation.review(root)
    original = root / "adjacent/review.json"
    historical = load(original)
    require(historical.pop("files_verified") is True and verified.pop("files_verified") is False,
            "unexpected input verification scope")
    require(verified == historical, "rotation summary differs from the original run")
    receipt = adapter.digest(original.read_bytes())
    plan = verified["plan"]
    rows, _ = recover.records()
    reject, = [r for r in rows if r["id"] == "050"]
    require((reject["stage"], reject["error"]) == ("h1", "Destination"), "reject changed")
    meta = dict(driver=DRIVER, review=receipt, core=plan["core"], checks=plan["checks"],
                reject=dict(case="050", bytes=int(reject["bytes"]), input_sha256=reject["sha256"].lower(),
                            error=reject["error"]),
                rust={k: verified[v]["rust"] for k, v in mod.SIDES.items()})
    previews = {}
    for side in mod.SIDES.values():
        for _, row in bench.jobs(root / side, mod.CASES, ["blunt"], 1):
            item = dict(bytes=int(row["bytes"]), out=int(row["out"]),
                        input_sha256=row["input_sha256"], expected=row["expected"])
            require(previews.setdefault(row["case"], item) == item, "preview differs across sides")
    return meta, previews


def review(root=rotation.ARCHIVE):
    folder = root / "adjacent"
    mod = protocol(folder / "adjacent.py")
    path = folder / "windows.jsonl"
    require(adapter.digest(path.read_bytes()) == WINDOWS, "archived windows changed")
    meta, previews = metadata(root, mod)
    pending, done, excluded = list(mod.schedule()), [], []
    earliest = utc(list(lines(root / "turns.jsonl"))[-1][1]["end"], "microseconds")
    for n, (_, row) in enumerate(lines(path), 1):
        label = f"window {n}"
        require(row["meta"] == meta and pending and type(row["round"]) is int and
                (row["round"], row["case"], row["order"]) == pending[0], f"{label}: plan")
        require(row["preview"] == previews[row["case"]] and 0 <= row["pre_cpu"] <= bench.PRE_LIMIT,
                f"{label}: preview or admission")
        start = utc(row["utc"], "milliseconds")
        require(start + timedelta(milliseconds=1) > earliest, f"{label}: chronology")
        earliest = start + timedelta(microseconds=row["wall_ns"] // 1000)
        phases = row["counters"]
        require(all(type(x) is int and x >= 0 for pair in phases for x in pair), f"{label}: clocks")
        for i, (a, b) in enumerate(zip(phases, phases[1:]), 1):
            require(0 <= b[0] - a[0] <= b[1] - a[1] and b[1] > a[1], f"{label}: CPU phase")
            if i <= len(row["warm"]) and busy(a, b) > bench.STOP_LIMIT:
                require(i == len(row["warm"]) and not row["requests"], f"{label}: warm stop")
        result = mod.assess(row)
        require(result == row["assessment"], f"{label}: assessment")
        if result["valid"]:
            done.append(row)
            pending.pop(0)
        else:
            excluded.append((n, row["case"], row["round"], len(row["requests"]), result["reason"]))
            print("excluded", n, row["case"], row["round"], result)
    require(not pending and excluded == [(2, "doc_002", 0, 192, "load"), (6, "doc_002", 1, 192, "load"),
                                         (7, "doc_002", 1, 0, "load"), (16, "doc_062", 4, 192, "load")],
            "incomplete or different attempts")
    mod.report(done, len(excluded))


if __name__ == "__main__":
    review()
