import argparse
import csv
import hashlib
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from inputs import generate

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent
if os.name == "nt":
    sys.path.insert(0, str(CRATE.parent / "compare"))
    import machine


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree(path):
    return {p.relative_to(path).as_posix(): digest(p) for p in sorted(path.rglob("*")) if p.is_file()}


def require_window(limit, wait):
    deadline = time.monotonic() + wait
    while True:
        load = machine.load(0.5)
        if load <= limit:
            return load
        if time.monotonic() > deadline:
            raise SystemExit(f"CPU {load}%, deferred")


def compiler():
    data = subprocess.check_output(
        ["cargo", "build", "--locked", "--release", "-j1", "--example", "events", "--message-format=json"],
        cwd=CRATE,
    )
    libraries = {
        row["target"]["name"]: path
        for row in map(json.loads, data.splitlines()) if row["reason"] == "compiler-artifact"
        for path in row["filenames"] if path.endswith(".rlib")
    }
    flags = ["rustc", "--edition=2024", "-Copt-level=3", "-Ccodegen-units=1", "-Cdebuginfo=0"]
    for directory in sorted({Path(file).parent for file in libraries.values()}):
        flags.extend(["-L", f"dependency={directory}"])
    for name in ("html5ever", "markup5ever_rcdom", "memchr", "pulldown_cmark", "pulldown_cmark_escape", "unicase"):
        flags.extend(["--extern", f"{name}={libraries[name]}"])
    return flags, libraries["allocation_counter"]


def control(root):
    for path, condition in (
        ("lib.rs", b"if simple::blocks(&mut output, source, first).is_ok()"),
        ("markdown.rs", b"if let Some(text) = simple::blocks(source)"),
    ):
        file = root / path
        data = file.read_bytes()
        if path == "lib.rs" and condition not in data:
            condition = b"if let Err(fallback) = simple::blocks(&mut output, source, first)"
            replacement = b"if true { render_document(&mut output, source, first)?; } else " + condition
        else:
            replacement = b"if false && " + condition[3:]
        if data.count(b"simple::blocks(") != 1 or data.count(condition) != 1:
            raise ValueError(f"{path}: check control entry")
        file.write_bytes(data.replace(condition, replacement))


def prepare(args):
    folder = args.folder
    for source in (args.source, args.before or args.source):
        if not (source / "lib.rs").is_file() or folder.is_relative_to(source.resolve()):
            raise ValueError(f"expected an src directory outside the results folder: {source}")
    folder.mkdir(parents=True, exist_ok=True)
    if any(folder.iterdir()):
        raise ValueError("use an empty folder")
    generate(folder / "inputs", args.corpus)
    shutil.copyfile(HERE / "paired.rs", folder / "paired.rs")
    for name, source in (("candidate", args.source), ("baseline", args.before or folder / "candidate")):
        destination = folder / name
        shutil.copytree(source, destination)
        if name == "baseline" and not args.before:
            control(destination)
    require_window(60, args.wait)
    flags, allocator = compiler()
    libs = []
    for name in ("baseline", "candidate"):
        require_window(60, args.wait)
        lib = folder / f"lib{name}.rlib"
        subprocess.run([*flags, "--crate-type=rlib", "--crate-name", name, "-o", lib,
                        folder / name / "lib.rs"], check=True)
        libs.extend(["--extern", f"{name}={lib}"])
    for kind in ("memory", "time"):
        require_window(60, args.wait)
        extras = ['--cfg', 'feature="measure-memory"', '--extern', f'allocation_counter={allocator}']
        subprocess.run([*flags, *libs, *(extras if kind == "memory" else []), "-o", folder / f"{kind}.exe",
                        folder / "paired.rs"], check=True)
    config = {
        "rustc": subprocess.check_output(["rustc", "-Vv"], text=True).strip(),
        "core": args.core,
        "control": "snapshot" if args.before else "general",
        "lock": digest(CRATE / "Cargo.lock"),
        "probe": digest(folder / "paired.rs"),
        "driver": digest(Path(__file__)),
        "machine": digest(Path(machine.__file__)),
        "source": {n: tree(folder / n) for n in ("baseline", "candidate", "inputs")},
        "programs": {n: digest(folder / n) for n in ("memory.exe", "time.exe")},
    }
    (folder / "build.json").write_text(json.dumps(config, indent=2) + "\n", encoding="utf-8")


def quiet(meta):
    return (
        meta["code"] == 0
        and meta["pre"] <= 42
        and meta["cpu"] is not None
        and meta["cpu"] <= 45
        and max(meta["samples"], default=0) <= 55
    )


def cached(path, plan_sha):
    sidecar = path.with_suffix(".json")
    if not path.is_file() or not sidecar.is_file():
        return False if path.exists() or sidecar.exists() else None
    meta = json.loads(sidecar.read_text(encoding="utf-8"))
    if digest(path) != meta["sha256"] or plan_sha != meta["plan"]:
        raise ValueError(f"{path}: sample or plan changed")
    if quiet(meta) != meta["valid"]:
        raise ValueError(f"{path}: inconsistent CPU gate")
    return meta["valid"]


def verify_snapshot(folder, config):
    if any(tree(folder / name) != saved for name, saved in config["source"].items()):
        raise ValueError("frozen source or inputs changed")
    if any(digest(folder / name) != expected for name, expected in config["programs"].items()):
        raise ValueError("program changed")


def measure(folder, paths, reverse, pairs, attempt, plan_sha, pre, config):
    name = ("ba" if reverse else "ab") + str(attempt)
    output = folder / (name + ".csv")
    env = dict(os.environ, BLUNT_PAIRS=str(pairs))
    env.pop("BLUNT_TREE", None)
    if reverse:
        env["BLUNT_REVERSE"] = "1"
    else:
        env.pop("BLUNT_REVERSE", None)
    samples = []
    start = last = machine.counter()
    with output.open("xb") as stream, subprocess.Popen([folder / "time.exe", *paths], env=env, stdout=stream) as proc:
        while True:
            try:
                code = proc.wait(timeout=0.25)
                break
            except subprocess.TimeoutExpired:
                now = machine.counter()
                samples.append(machine.busy(last, now))
                last = now
                if samples[-1] > 78:
                    proc.terminate()
                    proc.wait()
                    code = None
                    break
    end = machine.counter()
    if code == 0 and end[1] > last[1]:
        samples.append(machine.busy(last, end))
    mean = machine.busy(start, end) if end[1] > start[1] else None
    if code:
        raise RuntimeError(f"{name}: probe exited with {code}")
    verify_snapshot(folder, config)
    meta = {"pre": pre, "cpu": mean, "samples": samples, "code": code,
            "plan": plan_sha, "sha256": digest(output)}
    valid = meta["valid"] = quiet(meta)
    pending = output.with_suffix(".part")
    pending.write_text(json.dumps(meta) + "\n", encoding="utf-8")
    pending.replace(output.with_suffix(".json"))
    print(name, "accepted" if valid else "excluded", mean, flush=True)
    return valid


def select_inputs(root, cases):
    paths = list(root.iterdir())
    if cases:
        paths.extend((root / "real_forward.md").glob("*.md"))
        missing = set(cases) - {p.stem for p in paths}
        if missing:
            raise ValueError(f"unknown inputs: {missing}")
        paths = [p for p in paths if p.stem in cases]
    if not paths or len({p.stem for p in paths}) != len(paths):
        raise ValueError("empty input set or duplicate case names")
    return sorted(paths)


def run(args):
    folder = args.folder
    config = json.loads((folder / "build.json").read_text(encoding="utf-8"))
    if (config["core"] != args.core or config["driver"] != digest(Path(__file__))
            or config["machine"] != digest(Path(machine.__file__))
            or config["probe"] != digest(folder / "paired.rs")):
        raise ValueError("core, driver, probe or CPU policy changed")
    verify_snapshot(folder, config)
    paths = select_inputs(folder / "inputs", args.cases)
    plan = {"cases": [p.stem for p in paths], "pairs": args.pairs, "build": digest(folder / "build.json")}
    spec = folder / "plan.json"
    if spec.exists():
        if json.loads(spec.read_text(encoding="utf-8")) != plan:
            raise ValueError("case selection, build or pair count changed")
    else:
        spec.write_text(json.dumps(plan, indent=2) + "\n", encoding="utf-8")
    plan_sha = digest(spec)
    memory = folder / "memory.csv"
    memory_meta = folder / "memory.json"
    if not memory.exists():
        require_window(60, args.wait)
        temp = memory.with_suffix(".part")
        with temp.open("wb") as stream:
            subprocess.run([folder / "memory.exe", *paths], env=dict(os.environ, BLUNT_TREE="1"), stdout=stream, check=True)
        verify_snapshot(folder, config)
        stamp = {"plan": plan_sha, "sha256": digest(temp)}
        memory_meta.write_text(json.dumps(stamp) + "\n", encoding="utf-8")
        temp.replace(memory)
    sizes = checked_memory(folder, plan, plan_sha)
    for path in paths:
        files = path.iterdir() if path.is_dir() else (path,)
        if sum(file.stat().st_size for file in files) != sizes[path.stem][0]:
            raise ValueError(f"{path}: input bytes changed")
    if args.memory_only:
        return
    accepted = []
    for reverse, label in ((False, "ab"), (True, "ba")):
        deadline = time.monotonic() + args.wait
        for attempt in range(1000):
            path = folder / f"{label}{attempt}.csv"
            valid = cached(path, plan_sha)
            if valid is False:
                continue
            if valid is None:
                pre = max(require_window(42, max(0, deadline - time.monotonic())) for _ in range(2))
                valid = measure(folder, paths[::-1] if reverse else paths, reverse,
                                args.pairs, attempt, plan_sha, pre, config)
            if valid:
                accepted.append(path)
                break
            if time.monotonic() > deadline:
                raise SystemExit("no quiet sample, repeat run to resume")
    verify_snapshot(folder, config)
    summarize(folder, plan, accepted, sizes)


def checked_memory(folder, plan, plan_sha):
    path = folder / "memory.csv"
    stamp = json.loads(path.with_suffix(".json").read_text(encoding="utf-8"))
    if stamp != {"plan": plan_sha, "sha256": digest(path)}:
        raise ValueError("memory report changed")
    return memory_sizes(path, plan["cases"])


def memory_sizes(path, cases):
    with path.open(encoding="utf-8", newline="") as stream:
        rows = list(csv.DictReader(stream))
    if len(rows) != 2 * len(cases):
        raise ValueError("incomplete memory report")
    sizes = {}
    for i, row in enumerate(rows):
        case = cases[i // 2]
        size = int(row["bytes"]), int(row["out"])
        costs = [int(row[key]) for key in ("allocations", "total", "peak")]
        if (None in row or row["case"] != case or row["version"] != ("before", "after")[i % 2]
                or min(*size, *costs) < 0 or costs[2] > costs[1] or sizes.setdefault(case, size) != size):
            raise ValueError(f"{path}: bad memory row {i}")
    return sizes


def summarize(folder, plan, accepted, sizes):
    rows = {}
    if len(accepted) != 2:
        raise ValueError("incomplete comparison")
    for reverse, path in enumerate(accepted):
        with path.open(encoding="utf-8", newline="") as stream:
            data = list(csv.DictReader(stream))
        order = list(reversed(plan["cases"])) if reverse else plan["cases"]
        if len(data) != len(order) * plan["pairs"]:
            raise ValueError(f"{path}: incomplete measurement")
        repeats = {}
        for i, row in enumerate(data):
            index, pair = divmod(i, plan["pairs"])
            case = order[index]
            execution = (pair + reverse) % 2
            if row["case"] != case or int(row["round"]) != pair or row["order"] != ("ab", "ba")[execution]:
                raise ValueError(f"{path}: unexpected order")
            a, b, repeat = (int(row[key]) for key in ("baseline_ns", "candidate_ns", "repeat"))
            if (None in row or min(a, b, repeat) < 1 or repeats.setdefault(case, repeat) != repeat
                    or (int(row["bytes"]), int(row["out"])) != sizes[case]):
                raise ValueError(f"{path}: inconsistent row {i}")
            groups = rows.setdefault(case, [[], [], [], []])
            groups[execution].append(b / a)
            groups[2 + reverse].append(b / a)
    with (folder / "summary.csv").open("w", newline="", encoding="utf-8") as stream:
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow(["case", "ab_median", "ba_median", "forward_median", "reverse_median", "median", "p10", "p90"])
        for case, groups in rows.items():
            deciles = statistics.quantiles(groups[0] + groups[1], n=10, method="inclusive")
            ratios = (*map(statistics.median, groups), deciles[4], deciles[0], deciles[8])
            writer.writerow([case, *(round(r, 5) for r in ratios)])


def review(folder):
    spec = folder / "plan.json"
    plan_sha = digest(spec)
    plan = json.loads(spec.read_text(encoding="utf-8"))
    build = folder / "build.json"
    if plan["build"] != digest(build):
        raise ValueError("build receipt changed")
    cases, count = plan["cases"], plan["pairs"]
    inputs = json.loads(build.read_text(encoding="utf-8"))["source"]["inputs"]
    available = {Path(name.split("/")[0]).stem for name in inputs}
    available.update(Path(name).stem for name in inputs if name.startswith("real_forward.md/"))
    if (not cases or len(cases) != len(set(cases)) or not available.issuperset(cases)
            or type(count) is not int or count < 2 or count % 2):
        raise ValueError("invalid plan")
    sizes = checked_memory(folder, plan, plan_sha)
    accepted = []
    for label in ("ab", "ba"):
        files = {path.stem for path in folder.glob(f"{label}[0-9]*")}
        if not files or files != {f"{label}{i}" for i in range(len(files))}:
            raise ValueError(f"{label}: missing attempts")
        for i in range(len(files)):
            path = folder / f"{label}{i}.csv"
            if not path.is_file() or not path.with_suffix(".json").is_file():
                raise ValueError(f"{path}: incomplete attempt")
            if cached(path, plan_sha) != (i == len(files) - 1):
                raise ValueError(f"{label}: expected one final valid sample")
        accepted.append(path)
    with tempfile.TemporaryDirectory() as target:
        summarize(Path(target), plan, accepted, sizes)
        if digest(Path(target) / "summary.csv") != digest(folder / "summary.csv"):
            raise ValueError("summary changed")
    return [path.stem for path in accepted]


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("mode", choices=["prepare", "run", "review"])
    cli.add_argument("folder", type=Path)
    cli.add_argument("--before", type=Path)
    cli.add_argument("--source", type=Path)
    cli.add_argument("--corpus", type=Path)
    cli.add_argument("--core", type=int, default=(os.cpu_count() or 1) - 1)
    cli.add_argument("--pairs", type=int, default=16)
    cli.add_argument("--cases", nargs="+")
    cli.add_argument("--memory-only", action="store_true")
    cli.add_argument("--wait", type=int, default=30)
    args = cli.parse_args()
    if args.pairs < 2 or args.pairs % 2 or args.wait < 0:
        cli.error("choose a positive even pair count and a nonnegative wait")
    if args.mode == "run" and any((args.source, args.before, args.corpus)):
        cli.error("run uses the frozen preparation; set source, before and corpus only in prepare")
    args.source = args.source or CRATE / "src"
    args.folder = args.folder.resolve()
    if args.mode == "review":
        print("verified", *review(args.folder))
        sys.exit(0)
    if os.name != "nt":
        cli.error("prepare and run require Windows")
    machine.isolate(args.core)
    if args.mode == "prepare":
        prepare(args)
    else:
        run(args)
