import json
from datetime import datetime, timedelta, timezone
from hashlib import sha256

from browser.audit import require, unique
from report import check_measurement


SIDES = ("before", "after")


def lines(path):
    if not path.exists():
        return
    with path.open("rb") as stream:
        for n, raw in enumerate(stream, 1):
            require(raw.endswith(b"\n"), f"{path}:{n}: unfinished line")
            yield raw, json.loads(raw.decode("utf-8"), object_pairs_hook=unique)


def utc(value, precision):
    date = datetime.fromisoformat(value)
    require(date.tzinfo == timezone.utc and date.isoformat(timespec=precision) == value, "wrong UTC precision")
    return date


def check_turns(root, rounds, per_round, ready_at, *, complete=True):
    require(all((root / side).is_dir() for side in SIDES), "missing side")
    samples = {s: lines(root / s / "samples.jsonl") for s in SIDES}
    hashes = {s: sha256() for s in SIDES}
    counts = dict.fromkeys(SIDES, 0)
    plan = ((i, s) for i in range(rounds) for s in (SIDES if i % 2 == 0 else SIDES[::-1]))
    group = next(plan)
    remaining = per_round
    last_end = ready_at

    def check_bounds(bounds, label):
        require(bounds.keys() == counts.keys(), f"{label}: side set")
        for s in SIDES:
            require(type(bounds[s]["rows"]) is int and
                    bounds[s] == dict(rows=counts[s], sha256=hashes[s].hexdigest()), f"{label}: {s} prefix")

    for n, (_, turn) in enumerate(lines(root / "turns.jsonl"), 1):
        label = f"turn {n}"
        require(group is not None, f"{label}: extra turn")
        index, side = group
        require(type(turn["round"]) is int and (turn["round"], turn["side"]) == group,
                f"{label}: expected round {index} {side}")
        start, end = (utc(turn[k], "microseconds") for k in ("start", "end"))
        require(last_end <= start < end, f"{label}: time order")
        last_end = end
        check_bounds(turn["before"], label)
        stop = turn["after"][side]["rows"]
        require(type(stop) is int and 0 <= stop - counts[side] <= remaining, f"{label}: attempt limit")
        cursor = start
        while counts[side] < stop:
            item = next(samples[side], None)
            require(item is not None, f"{label}: missing row")
            raw, row = item
            require(type(row["round"]) is int and row["round"] == index and type(row["valid"]) is bool,
                    f"{label}: sample round or validity")
            wall = check_measurement(row, label)
            stamp = utc(row["utc"], "seconds")
            cursor = max(cursor + timedelta(microseconds=wall // 1000), stamp)
            require(cursor < stamp + timedelta(seconds=1) and cursor <= end, f"{label}: sample time")
            hashes[side].update(raw)
            counts[side] += 1
            remaining -= row["valid"]
        check_bounds(turn["after"], label)
        if remaining == 0:
            group = next(plan, None)
            remaining = per_round

    for side in SIDES:
        require(next(samples[side], None) is None, f"{side}: unlogged sample")
    require(not complete or group is None, "unfinished rotation")
    if group is not None:
        return (*group, remaining)
