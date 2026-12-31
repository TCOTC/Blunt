"""Recheck the six split confirmation windows, with one shared build per layout."""

import argparse
import csv
import io
import json
import re
import shutil
import sys
import tempfile
from hashlib import sha256
from pathlib import Path
from statistics import median

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import mirror
import pairs


CASES = "cross_inline_code real_forward 013 016 020 022 035 056 061 062 065 068 069".split()
SIDES = ("ab", "ba")
WINDOWS = tuple(f"w{i}" for i in range(1, 7))
FIXED = {"plan.json", "memory.json", "memory.csv", "summary.csv"}


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def encoded(data):
    return (json.dumps(data, indent=2, sort_keys=True, allow_nan=False) + "\n").encode()


def stage(src, dest, build, live, seen):
    dest.mkdir(parents=True)
    (dest / "build.json").write_bytes(build)
    if live:
        require((src / "build.json").read_bytes() == build, f"{src}: build changed")
        for name in ("time.exe", "memory.exe"):
            require(pairs.digest(src / name) == json.loads(build)["programs"][name], f"{src}: changed {name}")
    names = set()
    for path in src.iterdir():
        if path.name in FIXED or re.fullmatch(r"(ab|ba)[0-9]+\.(csv|json)", path.name):
            require(path.is_file() and not path.is_symlink(), path)
            shutil.copyfile(path, dest / path.name)
            names.add(path.name)
        else:
            require(live and path.name in {"inputs", "baseline", "candidate", "paired.rs", "build.json",
                                          "time.exe", "memory.exe"}, f"unexpected file: {path}")
    require(FIXED <= names, f"{src}: missing {sorted(FIXED - names)}")
    expected = dict(cases=CASES, pairs=24, build=sha256(build).hexdigest())
    require(json.loads((dest / "plan.json").read_bytes()) == expected, f"{src}: wrong confirmation plan")
    accepted, excluded = [], []
    for name in sorted(names - FIXED):
        if not name.endswith(".json"):
            continue
        meta = json.loads((dest / name).read_bytes())
        loads = [meta["pre"], *meta["samples"]]
        if meta["cpu"] is not None:
            loads.append(meta["cpu"])
        require(type(meta["valid"]) is bool and (not meta["valid"] or meta["samples"])
                and all(type(v) in (float, int) and 0 <= v <= 100 for v in loads), src / name)
        if meta["valid"]:
            require(meta["sha256"] not in seen, f"{src / name}: reused measurement")
            seen.add(meta["sha256"])
        (accepted if meta["valid"] else excluded).append(Path(name).stem)
    files = {name: pairs.digest(dest / name) for name in names}
    return dict(accepted=accepted, excluded=excluded, files=sha256(encoded(files)).hexdigest())


def stats(values):
    return dict(windows=values, median=median(values), low=min(values), high=max(values))


def review(root, temp, live):
    builds, memories, seen = {}, {}, set()
    records = {}
    values = {case: {side: [] for side in SIDES} for case in CASES}
    if not live:
        require({p.name for p in (root / "confirm").iterdir()} == {*WINDOWS, "review.json"}, "window set")
    for side in SIDES:
        parent = root / (f"r31-split-{side}" if live else side)
        data = (parent / "build.json").read_bytes()
        require(json.loads(data)["core"] == 10, f"{parent}: core")
        builds[side] = data
    for window in WINDOWS:
        rows = records[window] = {}
        folder = root / "confirm" / window
        if not live:
            require({p.name for p in folder.iterdir()} == set(SIDES), f"{window}: layouts")
        for side in SIDES:
            src = root / f"r31-split{window}-{side}" if live else folder / side
            dest = temp / window / side
            rows[side] = stage(src, dest, builds[side], live, seen)
            memory = pairs.digest(dest / "memory.csv")
            require(memories.setdefault(side, memory) == memory, f"{src}: allocation report changed")
        output = io.StringIO()
        mirror.compare(temp / window / "ab", temp / window / "ba", output)
        output.seek(0)
        for case, row in zip(CASES, csv.DictReader(output), strict=True):
            require(row["case"] == case, f"{window}: wrong mirror order")
            for side, field in zip(SIDES, ("median", "swapped_median"), strict=True):
                values[case][side].append(float(row[field]))

    cases = {}
    for case, data in values.items():
        ab, ba = data["ab"], data["ba"]
        lower = sum(max(a, b) < 1 for a, b in zip(ab, ba, strict=True))
        higher = sum(min(a, b) > 1 for a, b in zip(ab, ba, strict=True))
        cases[case] = dict(ab=stats(ab), ba=stats(ba), both_lower=lower, both_higher=higher,
                           review_slower=higher >= 5 and min(median(ab), median(ba)) > 1.01)
    return dict(builds={s: sha256(data).hexdigest() for s, data in builds.items()},
                memory=memories, attempts=records, cases=cases)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    source = cli.add_mutually_exclusive_group(required=True)
    source.add_argument("--live", type=Path)
    source.add_argument("--archive", type=Path)
    cli.add_argument("--pack", type=Path)
    args = cli.parse_args()
    if args.pack and not args.live:
        cli.error("--pack requires --live")
    with tempfile.TemporaryDirectory() as tmp:
        root, temp = args.live or args.archive, Path(tmp)
        result = encoded(review(root, temp, args.live is not None))
        if args.archive:
            require((root / "confirm/review.json").read_bytes() == result, "confirmation receipt differs")
        if args.pack:
            for side, digest in json.loads(result)["builds"].items():
                require(pairs.digest(args.pack / side / "build.json") == digest, f"{side}: wrong shared build")
            (temp / "review.json").write_bytes(result)
            shutil.copytree(temp, args.pack / "confirm", ignore=shutil.ignore_patterns("build.json"))
        sys.stdout.buffer.write(result)


if __name__ == "__main__":
    main()
