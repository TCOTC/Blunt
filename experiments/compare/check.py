import argparse
import csv
import os
from pathlib import Path

import corpus
import machine
import real
import scaling
import structures
from adapter import ENGINES, PARSERS, WORK, digest, start
from semantics import signature


def classify(actual, expected):
    if actual == expected:
        return "exact"
    try:
        return "equivalent" if signature(actual) == signature(expected) else "different"
    except ValueError:
        return "unclassified"


def samples(folder, documents, scale):
    if scale:
        for name, (source, html) in (scaling.cases() | scaling.controls()).items():
            yield "scale", name, source.encode(), html.encode()
        for name, (source, html) in scaling.probes().items():
            yield "boundary", name, source.encode(), html.encode()
        return
    for group, cases in (("common", corpus.cases()), ("probe", corpus.probes())):
        for name, (source, html) in cases.items():
            yield group, name, source.encode(), html.encode()
    if documents:
        for name, (source, expected) in real.sources(real.COMMON + real.BOUNDARIES).items():
            path = folder / f"{name}.md"
            path.write_bytes(source.encode())
            with start("blunt", path) as runner:
                if runner.error or digest(runner.html).upper() != expected:
                    raise RuntimeError(f"{name}: historical HTML digest differs")
                html = runner.html
            group = "document" if name[4:] in real.COMMON else "document_probe"
            yield group, name, path.read_bytes(), html
    yield "policy", "scheme", b"[title](z:z)\n", "Destination"


def verify_structure(path, engine, expected):
    with start(engine, path) as runner:
        if runner.error or runner.html != expected.encode("ascii"):
            raise ValueError(f"{path.stem} {engine}: {runner.error or runner.html!r}, expected {expected}")
        runner.batch(2)


def verify(folder, documents, engines, parse_only=False, scale=False):
    folder.mkdir(parents=True, exist_ok=True)
    if any(folder.iterdir()):
        raise ValueError("use an empty folder for each verification run")
    inputs = folder / "inputs"
    inputs.mkdir(exist_ok=True)
    failures = []
    rows = []
    if parse_only:
        for engine in PARSERS:
            for prefix, (source, expected) in structures.probes(engine != "cmark-parse").items():
                path = inputs / f"parse_{prefix}.md"
                path.write_bytes(source.encode())
                verify_structure(path, engine, expected)
    for group, name, source, expected in samples(inputs, documents, scale):
        if parse_only and group not in ("common", "document"):
            continue
        path = inputs / f"{name}.md"
        path.write_bytes(source)
        policy = isinstance(expected, str)
        if not policy:
            (inputs / f"{name}.html").write_bytes(expected)
        statuses = []
        for engine in engines:
            with start(engine, path) as runner:
                data, error = runner.html, runner.error
            if policy:
                status = "rejected" if expected == error else "accepted" if not error else "error"
            else:
                status = "error" if error else classify(data, expected)
            if status == "error" or group in ("common", "document") and status != "exact" or (
                not scale and engine == "blunt" and status not in ("exact", "rejected")
            ):
                failures.append((name, engine, status, error))
            if status not in ("exact", "rejected", "error"):
                (folder / f"{name}.{engine}.html").write_bytes(data)
            rows.append({
                "group": group, "case": name, "engine": engine, "status": status, "error": error,
                "bytes": len(source), "out": len(data), "input_sha256": digest(source),
                "expected": expected if policy else digest(expected),
                "actual": digest(data) if not error else "",
            })
            statuses.append(status)
            if parse_only:
                if status != "exact":
                    raise ValueError(f"{name} {engine}: HTML not identical")
                verify_structure(path, engine + "-parse", structures.EXPECTED[name])
                rows[-1]["engine"] += "-parse"
                rows[-1]["structure"] = structures.EXPECTED[name]
        print(name, *statuses, flush=True)
    if scale:
        usable = set(scaling.eligible(rows, engines, paired=True))
        for row in rows:
            if row["group"] == "scale" and row["case"] not in usable:
                row["group"] = "excluded"
    manifest = folder / ("checks.failed.csv" if failures else "checks.csv")
    staged = manifest.with_suffix(".csv.part")
    with staged.open("x", encoding="utf-8", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=rows[0].keys(), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)
    staged.replace(manifest)
    if failures:
        raise RuntimeError(f"inspect unexpected results: {failures}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--folder", type=Path, default=WORK / "run")
    parser.add_argument("--documents", action="store_true")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--parse", action="store_true")
    mode.add_argument("--scale", action="store_true")
    parser.add_argument("--engines", nargs="+", choices=ENGINES)
    parser.add_argument("--core", type=int, default=(os.cpu_count() or 1) - 1)
    args = parser.parse_args()
    if args.scale and args.documents:
        parser.error("--documents and --scale use separate input sets")
    if args.parse and args.engines:
        parser.error("--parse verifies all supported parser modes")
    if not args.engines:
        args.engines = ENGINES
    if len(set(args.engines)) != len(args.engines):
        parser.error("expected distinct engines")
    if args.parse:
        args.engines = [e.removesuffix("-parse") for e in PARSERS]
    machine.isolate(args.core)
    print("case", *args.engines)
    verify(args.folder.resolve(), args.documents, args.engines, args.parse, args.scale)
