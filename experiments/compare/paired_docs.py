import argparse
import csv
import io
import json
import os
import re
import sys
from collections import Counter, defaultdict
from contextlib import redirect_stdout
from pathlib import Path

import adapter
import bench
import contrast
import document_audit
import machine
import real
import recover
import report
from browser.audit import load

PEERS = adapter.ENGINES[1:]


def coverage(folder):
    history, _ = recover.records()
    summary = load(folder / "summary.json")
    raw = (folder / "coverage.csv").read_bytes()
    if (summary["manifest"] != recover.MANIFEST_HASH or summary["history"] != bench.session_id(history)
            or summary["coverage_sha256"] != adapter.digest(raw) or summary["documents"] != len(history)
            or summary["engines"] != list(adapter.ENGINES) or summary["failed_documents"] != []
            or summary["build_verified"] is not True):
        raise ValueError("incomplete or inconsistent coverage archive")

    table = csv.DictReader(io.StringIO(raw.decode("utf-8"), newline=""))
    if table.fieldnames != document_audit.COLUMNS:
        raise ValueError("coverage schema changed")
    docs, totals = {}, {}
    for source in history:
        key, policy = source["id"], source["error"]
        h1 = "" if policy else source["h1"].lower()
        baseline = "rejected" if policy else "exact"
        prior = "common" if key in real.COMMON else "boundary" if key in real.BOUNDARIES else "additional"
        origin = source["path"].split("/")[1] if source["path"].startswith(".tmp/") else "blunt"
        if source["path"].startswith(recover.GO_PREFIX):
            origin = source["revision"].split("@")[0]
        expected = dict(id=key, origin=origin, prior=prior, bytes=source["bytes"], input_sha256=source["sha256"].lower(),
                        expected_rejection=policy, h1=h1, input="verified", baseline=baseline)
        docs[key] = entries = {}
        for engine in adapter.ENGINES:
            r = next(table, None)
            if (not r or None in r or None in r.values() or r["engine"] != engine
                    or any(r[k] != v for k, v in expected.items())):
                raise ValueError(f"{key} {engine}: missing or inconsistent coverage")
            status = r["status"]
            if engine == "blunt" and status != baseline:
                raise ValueError(f"{key}: historical baseline changed")
            if policy:
                if status not in ("accepted", "rejected") or r["error"] != (policy if status == "rejected" else ""):
                    raise ValueError(f"{key}: invalid policy")
            else:
                exact = status == "exact"
                if (status not in ("exact", "equivalent", "different", "unclassified") or r["error"]
                        or not re.fullmatch("[0-9a-f]{64}", r["actual_sha256"]) or not r["out"].isdigit()
                        or exact != (r["actual_sha256"] == h1) or r["h1_match"] != str(exact)
                        or exact and engine != "blunt" and r["out"] != entries["blunt"]["out"]):
                    raise ValueError(f"{key} {engine}: invalid HTML evidence")
            group = "policy" if policy else r["prior"]
            totals.setdefault(group, {}).setdefault(engine, Counter())[status] += 1
            entries[engine] = r
    if next(table, None) is not None or Counter(g["blunt"]["origin"] for g in docs.values()) != summary["origins"]:
        raise ValueError("unexpected coverage rows or origins")
    if totals != summary["statuses"]:
        raise ValueError("coverage totals changed")
    return docs, summary["coverage_sha256"]


def cohort(docs, peer):
    engines = list(adapter.ENGINES) if peer == "all" else ["blunt", peer]
    ids = [k for k, group in docs.items() if all(group[e]["status"] == "exact" for e in engines)]
    return engines, ids


def inventory(docs):
    def describe(ids):
        return dict(ids=ids, documents=len(ids), bytes=sum(int(docs[i]["blunt"]["bytes"]) for i in ids),
                    origins=Counter(docs[i]["blunt"]["origin"] for i in ids))

    _, shared = cohort(docs, "all")
    by_peer = {}
    for peer in PEERS:
        strata = defaultdict(list)
        for k, group in docs.items():
            if k in shared:
                continue
            label = "policy" if group[peer]["expected_rejection"] else group[peer]["status"]
            strata["additional" if label == "exact" else label].append(k)
        by_peer[peer] = {label: describe(ids) for label, ids in strata.items()}
    return dict(frozen=describe(list(docs)), shared=describe(shared), by_peer=by_peer)


def plan(docs, digest, peer):
    engines, ids = cohort(docs, peer)
    if not ids:
        raise ValueError("empty byte-identical cohort")
    text = io.StringIO(newline="")
    writer = csv.writer(text, lineterminator="\n")
    writer.writerow("group case engine status error bytes out input_sha256 expected actual".split())
    for k in ids:
        for engine in engines:
            r = docs[k][engine]
            writer.writerow(["document", f"doc_{k}", engine, "exact", "", r["bytes"], r["out"],
                             r["input_sha256"], r["h1"], r["actual_sha256"]])
    checks = text.getvalue().encode()
    return dict(coverage_sha256=digest, ids=ids, engines=engines, checks=adapter.digest(checks)), checks


def prepare(folder, inputs, docs, digest, peer):
    meta, checks = plan(docs, digest, peer)
    target = folder / "inputs"
    folder.mkdir(parents=True)
    target.mkdir()
    engines = meta["engines"]
    build = bench.build_id(engines)
    for k in meta["ids"]:
        source = inputs / f"{k}.md"
        row = docs[k]["blunt"]
        expected = dict(bytes=row["bytes"], sha256=row["input_sha256"].upper())
        if document_audit.frozen_input(source, expected) != "verified":
            raise ValueError(f"invalid frozen input {k}")
        path = target / f"doc_{k}.md"
        path.write_bytes(source.read_bytes())
        if adapter.digest(path.read_bytes()) != row["input_sha256"]:
            raise ValueError(f"input changed {k}")
        for engine in engines:
            with adapter.start(engine, path) as run:
                if run.error or len(run.html) != int(row["out"]) or adapter.digest(run.html) != row["h1"]:
                    raise ValueError(f"{k} {engine}: historical output changed")
                if engine == "blunt":
                    path.with_suffix(".html").write_bytes(run.html)
    if build != bench.build_id(engines):
        raise ValueError("build changed during replay")
    meta["build"] = bench.session_id(build)
    (folder / "replay.json").write_text(json.dumps(meta, indent=2), encoding="utf-8")
    staged = folder / "checks.csv.part"
    staged.write_bytes(checks)
    staged.replace(folder / "checks.csv")


def check_files(folder, docs, ids):
    inputs = folder.resolve() / "inputs"
    for k in ids:
        row = docs[k]["blunt"]
        for ext, size, sha in (("md", "bytes", "input_sha256"), ("html", "out", "h1")):
            path = inputs / f"doc_{k}.{ext}"
            expected = dict(bytes=row[size], sha256=row[sha].upper())
            status = document_audit.frozen_input(path, expected)
            if status != "verified":
                raise ValueError(f"replay file {status}: {path}")


def checked_plan(folder, docs, digest, peer, *, verify_files):
    meta, _ = plan(docs, digest, peer)
    recorded = load(folder / "replay.json")
    config = load(folder / "build.json")
    meta["build"] = bench.session_id({k: v for k, v in config.items() if k not in ("core", "checks", "rounds")})
    if recorded != meta or config["engines"] != meta["engines"] or config["checks"] != meta["checks"]:
        raise ValueError("paired session changed")
    if verify_files:
        check_files(folder, docs, meta["ids"])
    return meta, config


def review(folder, docs, digest, peer, *, verify_files=False):
    meta, _ = checked_plan(folder, docs, digest, peer, verify_files=verify_files)
    with redirect_stdout(sys.stderr):
        rows = report.summary(folder, 2, allow_partial=False, include_rounds=True)
    times = {(r["case"], r["engine"]): r["round_ns"] for r in rows}
    return {
        k: {e: contrast.ratios(times[f"doc_{k}", "blunt"], times[f"doc_{k}", e]) for e in meta["engines"][1:]}
        for k in meta["ids"]
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("audit", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--prepare", type=Path)
    mode.add_argument("--review", type=Path)
    parser.add_argument("--verify-files", action="store_true")
    parser.add_argument("--peer", choices=("all", *PEERS))
    parser.add_argument("--inputs", type=Path, default=real.FROZEN)
    parser.add_argument("--core", type=int, default=(os.cpu_count() or 1) - 1)
    args = parser.parse_args()
    if bool(args.peer) != bool(args.prepare or args.review):
        parser.error("pair --peer with --prepare or --review")
    if args.verify_files and not args.review:
        parser.error("--verify-files requires --review")
    docs, digest = coverage(args.audit)
    result = dict(coverage_sha256=digest, **inventory(docs))
    if args.prepare:
        machine.isolate(args.core)
        prepare(args.prepare, args.inputs.resolve(), docs, digest, args.peer)
    if args.review:
        ratios = review(args.review, docs, digest, args.peer, verify_files=args.verify_files)
        result.update(peer=args.peer, ratios=ratios)
        if args.verify_files:
            result["files_verified"] = True
    print(json.dumps(result, indent=2))
