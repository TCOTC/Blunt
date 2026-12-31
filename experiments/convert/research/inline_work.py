"""Compare first-pass observation costs over a verified inline_trace report."""

import argparse
import csv
import io
import json
import re
from collections import Counter, defaultdict
from contextlib import redirect_stdout
from itertools import groupby
from pathlib import Path
from types import SimpleNamespace

from inline_trace import encoded, lf, read_events, report, require, sha, tsv

CONTROLS = {"hidden": b"<u>\x60</u>[x](z:z\x60)", "literal": b"x \x60<u32>\x60",
            "prefix": b"[x](z:z)\n\n<q>"}
ANGLES = re.compile(rb"[<>]")
MARK = re.compile(rb"[\x60<]")
END = re.compile(rb"[\x60<>]")
BASE = ("first_calls", "first_span", "runs", "run_span", "inner_calls", "inner_span")
FIELDS = [*BASE, *("global_saved_" + k for k in BASE), *("text_saved_" + k for k in BASE[2:]),
          "global_added_calls", "global_added_span", "token_calls", "token_span",
          "text_guards", "first_reads", "left_reads", "omitted_with_tick"]


def match(raw, first, names, counts):
    at = first
    while at >= 0:
        end = ANGLES.search(raw, at + 1)
        counts["global_added_calls"] += 1
        counts["global_added_span"] += (end.end() if end else len(raw)) - at - 1
        if not end:
            break
        counts["token_calls"] += 1
        counts["token_span"] += end.end() - at
        if end[0] == b"<":
            at = end.start()
            continue
        name = raw[at + 1:end.start()].rstrip(b" \t\n\r\f").removeprefix(b"/")
        if name.lower() in names:
            return at
        at = raw.find(b"<", end.end())
    return -1


def search(source, start, end, code):
    counts = Counter(runs=1, run_span=end - start)
    pos = start
    while pos < end:
        hit = MARK.search(source, pos, end)
        counts["inner_calls"] += 1
        counts["inner_span"] += (hit.end() if hit else end) - pos
        if not hit:
            break
        pos = hit.end()
        if hit[0] == b"<":
            if code:
                stop = END.search(source, pos, end)
                pos = end if not stop else stop.start() + int(stop[0] == b">")
        else:
            while pos < end and source[pos] == 96:
                pos += 1
    return counts


def first_pass(doc, events, raw, names, omissions):
    key = doc["id"]
    counts = Counter()
    if doc["prepare"] == "0":
        return "outside", -1, counts
    (first, size), = [(a, b) for kind, a, b in events if kind == "prepare"]
    require(0 < size <= len(raw) and size == int(doc["generic_bytes"]), key)
    original = raw[len(raw) - size:]
    require(original.find(b"<") == first >= 0, key)
    hit = match(original, first, names, counts)
    if doc["prefix_error"] == "1":
        return "prefix_error", hit, counts
    restart = int(doc["restart_at"])
    require(0 <= restart <= size == int(doc["main_bytes"]), f"offset mapping changed: {key}")
    source = original[restart:]
    tick = source.find(b"\x60")
    counts.update(first_calls=1, first_span=len(source) if tick < 0 else tick + 1)
    scope = attempt = 0
    pending = []
    for kind, a, b in events:
        if kind == "pass":
            attempt += 1
            if attempt > 1:
                break
            require((a, b) == (len(source), 0), key)
        elif kind == "paired":
            require((a, b) == (len(source), int(tick >= 0)), f"need baseline observation: {key}")
        elif kind in ("text", "code"):
            work = search(source, a, b, kind == "code")
            counts.update(work)
            if kind == "code":
                continue
            counts["text_guards"] += 1
            counts["first_reads"] += int(a < b)
            if a < b and source[a] == 96:
                continue
            if a < b and a:
                counts["left_reads"] += 1
                if source[a - 1] == 60:
                    continue
            counts.update({"text_saved_" + k: v for k, v in work.items()})
            if source.find(b"\x60", a, b) >= 0:
                pending.append((a, b))
        elif kind == "finish":
            scope += 1
            require(not (a or b) or (hit >= 0 and not pending), (key, scope, hit, pending))
            omissions.extend([key, scope, left, right] for left, right in pending)
            counts["omitted_with_tick"] += len(pending)
            pending.clear()
    require(attempt and not pending, key)
    if hit < 0:
        counts.update({"global_saved_" + k: counts[k] for k in BASE})
    return "skip" if hit < 0 else "keep", hit, counts


def audit(root, expected):
    summary = root / "summary.json"
    require(summary.is_file(), "run inline_trace.py report first")
    with redirect_stdout(io.StringIO()):
        report(SimpleNamespace(folder=root, match_trace=None, expect=summary))
    ticks = (root / "src/inline/ticks.rs").read_bytes()
    require(b"Event::Text(_) => self.runs(source, range.start, range.end, false)" in ticks,
            "need unfiltered Text baseline")
    table = (root / "src/inline.rs").read_bytes().split(b"elements!(", 1)[1].split(b");", 1)[0]
    names = set(re.findall(rb'"([a-z]+)"', table))
    probe = (root / "src/inline_trace.rs").read_bytes()
    for key, raw in CONTROLS.items():
        require(json.dumps(raw.decode()).encode() in probe, f"control changed: {key}")
    raw = (root / "trace.tsv").read_bytes() + (root / "prefix.tsv").read_bytes()
    trace = csv.DictReader(io.StringIO(raw.decode(), newline=""), delimiter="\t")
    docs = csv.DictReader(io.StringIO((root / "documents.tsv").read_text(encoding="utf-8")), delimiter="\t")
    rows, omissions, totals = [], [], defaultdict(Counter)
    for doc, (key, events) in zip(docs, groupby(trace, lambda r: r["id"]), strict=True):
        require(doc["id"] == key, key)
        data = CONTROLS[key] if key in CONTROLS else (root / f"cases/{key}.md").read_bytes()
        require(len(data) == int(doc["size"]), key)
        decision, hit, counts = first_pass(doc, list(read_events(events)), data, names, omissions)
        rows.append(dict(id=key, group=doc["group"], decision=decision, hit=hit,
                         **{field: counts[field] for field in FIELDS}))
        if key in CONTROLS or doc["status"] != "ok":
            continue
        for part in ("success", decision):
            totals[part].update(counts)
            totals[part]["documents"] += 1
    table = tsv(rows)
    result = dict(summary=sha(summary.read_bytes()), driver=sha(lf(Path(__file__).read_bytes())),
                  table=sha(table), omissions=omissions,
                  totals={k: dict(documents=c["documents"], **{f: c[f] for f in FIELDS})
                          for k, c in totals.items()})
    if expected:
        require(result == json.loads(expected.read_bytes()), "work report differs")
    for name, data in (("work.tsv", table), ("work.json", encoded(result))):
        path = root / name
        if path.exists():
            require(path.read_bytes() == data, f"changed output: {path}")
        else:
            with path.open("xb") as out:
                out.write(data)
    print(encoded(result).decode(), end="")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("folder", type=Path)
    cli.add_argument("--expect", type=Path)
    args = cli.parse_args()
    audit(args.folder, args.expect)
