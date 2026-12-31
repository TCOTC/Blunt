"""Diagnose one complete Blunt/pulldown pair against a matching frozen inline trace."""

import argparse
import csv
import io
import json
import re
import sys
from collections import Counter, defaultdict
from contextlib import redirect_stdout
from pathlib import Path
from types import SimpleNamespace

import adapter
import compare_builds
import contrast
import paired_docs
import rotation
from browser.audit import load, require

sys.path.insert(0, str(adapter.HERE.parent / "convert/research"))
import inline_trace as trace


INLINE = trace.HERE / "results/inline"


def observations(root, source, docs, *, full):
    summary = load(root / "summary.json")
    receipt = load(root / "receipt.json")
    revision = receipt["revision"]
    require(re.fullmatch("[0-9a-f]{40}", revision or "") and
            revision == summary["revision"] == source["base_commit"], "trace revision")
    require(trace.sha(trace.encoded(receipt)) == summary["receipt"]
            and trace.sha(trace.encoded(receipt["source"])) == summary["source"], "trace receipt")
    manifest = trace.sha(trace.lf((trace.HERE.parent / trace.MANIFEST).read_bytes()))
    require(receipt["source"][trace.MANIFEST] == manifest, "trace manifest")
    prefix = "experiments/convert/"
    built = {p.removeprefix(prefix): v for p, v in source["sources"].items() if p.startswith(prefix)}
    require(built == {p: v for p, v in receipt["source"].items() if p == "Cargo.toml" or p.startswith("src/")},
            "converter differs from timed build")
    expected = {}
    for k, group in docs.items():
        ref = group["blunt"]
        expected[f"cases/{k}.md"] = ref["input_sha256"]
        if not ref["expected_rejection"]:
            expected[f"cases/{k}.h1"] = ref["h1"]
    require(expected == {p: h for p, h in receipt["files"].items() if p.startswith("cases/")}, "trace cases")
    tables = {name: (root / name).read_bytes() for name in ("documents.tsv", "passes.tsv")}
    require(summary["tables"] == {name: trace.sha(data) for name, data in tables.items()}, "trace tables")
    if full:
        require((root / "trace.tsv").is_file() and (root / "prefix.tsv").is_file(), "complete local trace required")
        with redirect_stdout(sys.stderr):
            files = trace.source(trace.HERE.parent, revision)
        require({p: trace.sha(data) for p, data in files.items()} == receipt["source"], "trace source changed")
        trace.instrument(files)
        expected.update({p: trace.sha(data) for p, data in files.items()})
        require(expected == receipt["files"], "instrumentation changed")
        with redirect_stdout(io.StringIO()):
            trace.report(SimpleNamespace(folder=root, match_trace=None, expect=root / "summary.json"))

    def table(name):
        return csv.DictReader(io.StringIO(tables[name].decode(), newline=""), delimiter="\t")

    first = {p["id"]: p for p in table("passes.tsv") if p["attempt"] == "1"}
    return {d["id"]: (d, first.get(d["id"], {})) for d in table("documents.tsv")}


def grouping(session, root=None, *, verify_files=False, expect=None):
    docs, digest = paired_docs.coverage(adapter.HERE / "results/coverage")
    meta, cfg = paired_docs.checked_plan(session, docs, digest, "pulldown", verify_files=verify_files)
    source, _ = rotation.receipt(session)
    cases, identity = compare_builds.archive(session, cfg)
    require(list(cases) == [f"doc_{k}" for k in meta["ids"]], "paired order")
    tables = root or INLINE
    observed = observations(tables, source, docs, full=root is not None)
    identity.update(revision=source["base_commit"],
                    source=adapter.digest((session / "source.json").read_bytes()),
                    coverage=digest, checks=cfg["checks"], summary=adapter.digest((tables / "summary.json").read_bytes()))
    groups, origins = defaultdict(Counter), defaultdict(Counter)
    results = {}
    for k in meta["ids"]:
        d, p = observed[k]
        ref = docs[k]["blunt"]
        pair = cases[f"doc_{k}"]
        timing = contrast.ratios(pair["blunt"]["round_ns"], pair["pulldown"]["round_ns"])
        route = "direct" if d["main"] == "0" else "generic"
        if d["prepare"] == "1":
            route = "prepared"
            if p["ticks"] == "1":
                route = "excludable" if d["group"] in ("old", "extra") else "candidate"
                if int(p["hidden_tokens"]):
                    route = "shield" if int(p["shield_ranges"]) else "hidden"
        calls = sum(int(p.get(f, 0)) for f in ("text", "code"))
        span = sum(int(p.get(f, 0)) for f in ("text_bytes", "code_bytes"))
        results[k] = dict(origin=ref["origin"], prior=ref["prior"], input_sha256=ref["input_sha256"],
                          bytes=int(ref["bytes"]), route=route, group=d["group"], main_bytes=int(d["main_bytes"]),
                          calls=calls, span=span, breaks=int(d["break"]), replay=max(0, int(d["pass"]) - 1), **timing)
        groups[route].update(calls=calls, span=span)
        for counts in (groups[route], origins[ref["origin"]]):
            counts.update(documents=1, bytes=int(ref["bytes"]))
            counts[timing["direction"]] += 1
    result = dict(identity=identity, frozen=len(docs), exact=len(results), groups=groups,
                  origins=origins, documents=results)
    if expect:
        require(trace.encoded(result) == trace.encoded(load(expect)), "grouping differs")
    return result


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--session", type=Path, required=True)
    cli.add_argument("--trace", type=Path, help="recheck a complete local trace including source and cases")
    cli.add_argument("--verify-files", action="store_true", help="also check the timed session's input and HTML files")
    cli.add_argument("--expect", type=Path, help="check the complete recomputed grouping against this JSON")
    args = cli.parse_args()
    result = grouping(args.session, args.trace, verify_files=args.verify_files, expect=args.expect)
    print("full trace" if args.trace else "archived tables",
          "with session files" if args.verify_files else "without session files", file=sys.stderr)
    print(json.dumps(result, indent=2, allow_nan=False))
