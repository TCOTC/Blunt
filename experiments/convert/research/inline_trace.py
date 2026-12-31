"""Prepare a test-only converter and audit the event trace from one conversion per document."""

import argparse
import csv
import hashlib
import io
import json
import re
from collections import Counter
from itertools import groupby
from pathlib import Path

HERE = Path(__file__).resolve().parent
MANIFEST = "research/documents.tsv"
FILES = ("Cargo.toml", "Cargo.lock", "examples/verification/spec.rs", MANIFEST)
PARSERS = "main break style retry placeholder prior visibility definitions".split()
STAGES = "generic prepare prefix_error restart pass paired event label decoration".split()
FIELDS = ("text text_bytes code code_bytes scopes hidden_tokens hidden_scopes hidden_scope_bytes "
          "shield_ranges shield_scopes shield_scope_bytes").split()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encoded(data):
    return (json.dumps(data, sort_keys=True, indent=2) + "\n").encode()


def lf(raw):
    return raw.replace(b"\r\n", b"\n")


def tools():
    return {p.name: sha(lf(p.read_bytes())) for p in (Path(__file__), HERE / "inline_trace.rs")}


def source(crate, revision):
    if revision:
        require(re.fullmatch("[a-f0-9]{40}", revision), "expected a full commit id")
        from source_identity import tracked

        prefix = "experiments/convert/"
        raw = tracked(revision, [prefix + p for p in ("src", *FILES)], "converter")
        return {k.removeprefix(prefix): lf(v) for k, v in raw.items()}
    paths = [crate / p for p in FILES] + sorted((crate / "src").rglob("*.rs"))
    return {p.relative_to(crate).as_posix(): lf(p.read_bytes()) for p in paths}


def manifest(data):
    table = csv.DictReader(io.StringIO(data.decode(), newline=""), delimiter="\t")
    require(table.fieldnames[0] == "id", "expected id as first column")
    rows = {}
    for index, row in enumerate(table, 1):
        key = row["id"]
        require(None not in row and None not in row.values() and re.fullmatch("[0-9]+", key)
                and int(key) == index, f"bad manifest row {index}")
        require((row["stage"], row["error"]) in {("ok", ""), ("h1", "Destination")}, key)
        rows[key] = row
    require(rows, "empty manifest")
    return rows


def instrument(files):
    constructors = sum(data.count(b"Parser::new") for path, data in files.items()
                       if path in ("src/lib.rs", "src/inline.rs") or path.startswith("src/inline/"))

    def splice(name, needle, replacement, expected=1):
        path = f"src/{name}.rs"
        data = files[path].decode()
        require(data.count(needle) == expected, f"changed anchor in {path}: {needle}")
        files[path] = data.replace(needle, replacement).encode()

    def observe(name, anchor, kind, a="0", b="0"):
        call = f'#[cfg(test)] crate::inline_trace::record("{kind}", {a}, {b});\n'
        splice(name, anchor, call + anchor)

    def parser(name, expr, stage, text, count=1):
        nonlocal constructors
        call = f"#[cfg(test)] crate::inline_trace::record({stage}, {text}.len(), 0);"
        splice(name, expr, "{ " + call + " " + expr + " }", count)
        constructors -= count

    splice("lib", "mod address;", "#[cfg(test)]\nmod inline_trace;\nmod address;")
    files["src/inline_trace.rs"] = lf((HERE / "inline_trace.rs").read_bytes())
    observe("lib", "let options = Options::ENABLE_STRIKETHROUGH", "generic",
            "source.len()", "usize::from(first.is_some())")
    parser("lib", "Parser::new_ext(source, options)", '"main"', "source", 2)
    splice("lib", "render(output, original_len, prefix)?;",
           """if let Err(error) = render(output, original_len, prefix) {
            #[cfg(test)] crate::inline_trace::record("prefix_error", 0, 0);
            return Err(error);
        }""")
    observe("lib", "let original = events.map(", "restart", "restart", "usize::from(references)")
    observe("inline/breaks", "let bytes = source.as_bytes();", "prepare", "first", "source.len()")
    for text in ("probe", "prefix"):
        parser("inline/breaks", f"Parser::new_ext({text}, options)", '"break"', text)
    parser("inline/styles", "Parser::new_ext(input, Options::ENABLE_STRIKETHROUGH)", '"style"', "input")
    parser("inline/retry", "Parser::new_ext(before, options)", '"prior"', "before")
    parser("inline/retry", "Parser::new_ext(text, options)", '"visibility"', "text")
    parser("inline/labels", "Parser::new_ext(source, options)", '"definitions"', "source", 3)
    parser("inline/labels", "Parser::new_with_broken_link_callback(input, options, Some(missing))",
           'if replay { "placeholder" } else { "retry" }', "input")
    require(constructors == 0, "review Parser constructors")
    observe("inline", "let collapsed = literal::collapse(", "pass", "source.len()",
            "usize::from(projected.is_some())")
    observe("inline", "let mut pending = Openings::default();", "paired", "source.len()",
            "usize::from(block.is_some())")
    observe("inline", "let (mut event, range) = located;", "event")
    observe("inline", "labels.observe(source, &event, &range, literal);", "label")
    observe("inline", "if let Some(event) = styles.observe(", "decoration")
    splice("inline/ticks", "let mut pos = start;",
           """#[cfg(test)] crate::inline_trace::record(if code { "code" } else { "text" }, start, end);
        let mut pos = start;""")
    observe("inline/ticks", "self.hidden |= hidden;", "token", "usize::from(hidden)")
    splice("inline/ticks", "if self.hidden {\n            self.resolve(shield);\n        }",
           """#[cfg(test)] let initial = shield.len();
        if self.hidden {
            self.resolve(shield);
        }
        #[cfg(test)] crate::inline_trace::record("finish", usize::from(self.hidden), shield.len() - initial);""")


def prepare(args):
    files = source(args.crate.resolve(), args.revision)
    receipt = dict(revision=args.revision, tools=tools(),
                   source={k: sha(v) for k, v in files.items()})
    instrument(files)
    for key, row in manifest(files[MANIFEST]).items():
        data = (args.corpus / f"inputs/{key}.md").read_bytes()
        require(sha(data) == row["sha256"].lower() and len(data) == int(row["bytes"]), key)
        files[f"cases/{key}.md"] = data
        if not row["error"]:
            html = (args.corpus / f"current/{key}.h1").read_bytes()
            require(sha(html) == row["h1"].lower(), key)
            files[f"cases/{key}.h1"] = html
    receipt["files"] = {k: sha(v) for k, v in files.items()}
    args.folder.mkdir(parents=True)
    for name, data in files.items():
        path = args.folder / name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(data)
    (args.folder / "receipt.json").write_bytes(encoded(receipt))


def groups(root, rows):
    source = (root / "src/inline.rs").read_bytes()
    table = source.split(b"elements!(", 1)[1].split(b");", 1)[0]
    names = re.findall(rb'"([^"]+)"', table)
    require(names and all(re.fullmatch(b"[a-z]+", n) for n in names), "review element names")
    pattern = b"|".join(names)
    old = re.compile(rb"</?(?:" + pattern + rb"|code|br)(?![a-z])", re.I)
    token = re.compile(rb"</?(?:" + pattern + rb")(?=[\t\n\f\r >])", re.I)
    for key, row in rows.items():
        raw = (root / f"cases/{key}.md").read_bytes()
        if row["error"]:
            yield key, "rejected"
        elif b"<" not in raw:
            yield key, "plain"
        elif not old.search(raw):
            yield key, "old"
        else:
            yield key, "candidate" if token.search(raw) else "extra"


def read_events(events):
    for row in events:
        require(None not in row and None not in row.values(), "malformed trace")
        yield row["kind"], int(row["a"]), int(row["b"])


def analyze(key, events, group, status, size, passes):
    require(next(events, None) == (status, size, 0), f"outcome: {key}")
    counts = Counter()
    current = None
    span = calls = hidden = 0
    for kind, a, b in events:
        require(a >= 0 and b >= 0 and kind in PARSERS + STAGES + ["text", "code", "token", "finish"],
                (key, kind, a, b))
        counts[kind] += 1
        if kind in PARSERS or kind == "generic":
            counts[kind + "_bytes"] += a
        if kind == "restart":
            counts["restart_at"], counts["references"] = a, b
        elif kind == "pass":
            require(not calls and not hidden and counts["pass"] == counts["paired"] + 1, key)
            current = dict(id=key, group=group, attempt=counts[kind], extent=a, projected=b,
                           ticks=0, **dict.fromkeys(FIELDS, 0))
            passes.append(current)
        elif kind == "paired":
            require(counts["pass"] == counts["paired"] and current["extent"] == a and b <= 1, key)
            current["ticks"] = b
        elif kind in ("text", "code"):
            require(current["ticks"] and a <= b <= current["extent"], (key, kind, a, b))
            current[kind] += 1
            current[kind + "_bytes"] += b - a
            span += b - a
            calls += 1
        elif kind == "token":
            hidden += a
        elif kind == "finish":
            require(a == bool(hidden) and (not b or a) and (not hidden or calls), key)
            current["scopes"] += bool(calls)
            current["hidden_tokens"] += hidden
            current["hidden_scopes"] += a
            current["hidden_scope_bytes"] += span * a
            current["shield_ranges"] += b
            current["shield_scopes"] += bool(b)
            current["shield_scope_bytes"] += span * bool(b)
            span = calls = hidden = 0
    require(not calls and not hidden, f"unfinished scope: {key}")
    require(counts["pass"] == counts["paired"] == counts["restart"] + counts["retry"] +
            counts["placeholder"], f"resolve count: {key}")
    require(counts["main"] == counts["generic"] <= 1 and counts["prepare"] <= counts["main"]
            and counts["prepare"] == counts["restart"] + counts["prefix_error"],
            f"initial parser count: {key}")
    if counts["prefix_error"]:
        require(status != "ok" and not counts["pass"], f"prefix failure: {key}")
    keys = STAGES + ["generic_bytes"] + [k for p in PARSERS for k in (p, p + "_bytes")]
    return dict(id=key, status=status, group=group, size=size, restart_at=counts.get("restart_at", ""),
                references=counts.get("references", ""), **{k: counts[k] for k in keys})


def tsv(rows):
    out = io.StringIO()
    writer = csv.DictWriter(out, rows[0].keys(), delimiter="\t", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return out.getvalue().encode()


def summarize(docs, passes):
    result = {"documents": len(docs), "parsers": {}, "observations": {}}
    for stage in PARSERS:
        result["parsers"][stage] = dict(calls=sum(d[stage] for d in docs),
                                         bytes=sum(d[stage + "_bytes"] for d in docs))
    for name, rows in (("first", [r for r in passes if r["attempt"] == 1]),
                       ("replay", [r for r in passes if r["attempt"] > 1])):
        result["observations"][name] = dict(
            attempts=len(rows),
            hidden_ids=sorted({r["id"] for r in rows if r["hidden_tokens"]}),
            shield_ids=sorted({r["id"] for r in rows if r["shield_ranges"]}),
            **{field: sum(r[field] for r in rows) for field in FIELDS},
        )
    return result


def report(args):
    root = args.folder
    receipt = json.loads((root / "receipt.json").read_bytes())
    require(receipt["tools"] == tools(), "driver or probe changed")
    for path, expected in receipt["files"].items():
        require(sha((root / path).read_bytes()) == expected, path)
    rows = manifest((root / MANIFEST).read_bytes())
    plan = {k: (g, rows[k]["error"] or "ok", int(rows[k]["bytes"])) for k, g in groups(root, rows)}
    plan.update(hidden=("control", "Destination", 17), literal=("control", "ok", 9))
    raw = (root / "trace.tsv").read_bytes()
    if args.match_trace:
        require(raw == args.match_trace.read_bytes(), "raw trace differs")
    prefix = (root / "prefix.tsv").read_bytes()
    plan["prefix"] = ("control", "Destination", len(b"[x](z:z)\n\n<q>"))
    trace = csv.DictReader(io.StringIO((raw + prefix).decode(), newline=""), delimiter="\t")
    require(trace.fieldnames == ["id", "kind", "a", "b"], "trace schema")
    docs, passes = [], []
    for key, events in groupby(trace, lambda r: r["id"]):
        docs.append(analyze(key, read_events(events), *plan[key], passes))
    require([r["id"] for r in docs] == list(plan), "missing or reordered cases")
    first = {r["id"]: r for r in passes if r["attempt"] == 1}
    by_id = {d["id"]: d for d in docs}
    require(by_id["prefix"]["prefix_error"] == 1, "prefix control")
    require(first["hidden"]["shield_ranges"] and by_id["hidden"]["retry"], "positive control")
    literal = first["literal"]
    require(not literal["hidden_tokens"] and (literal["code"] or not literal["ticks"]), "negative control")
    for row in first.values():
        if row["group"] in ("old", "extra"):
            require(not row["hidden_tokens"], f"hidden token in excluded document: {row['id']}")
    tables = {"documents.tsv": tsv(docs), "passes.tsv": tsv(passes)}
    result = dict(revision=receipt["revision"], source=sha(encoded(receipt["source"])),
                  receipt=sha(encoded(receipt)), trace=sha(raw), prefix=sha(prefix),
                  tables={k: sha(v) for k, v in tables.items()})
    docs = [r for r in docs if r["group"] != "control"]
    passes = [r for r in passes if r["group"] != "control"]
    for name in ("success", "rejected"):
        subset = [r for r in docs if (r["status"] == "ok") == (name == "success")]
        ids = {r["id"] for r in subset}
        result[name] = summarize(subset, [r for r in passes if r["id"] in ids])
    result["first_by_group"] = {}
    for name in ("old", "extra", "candidate"):
        chosen = [r for r in first.values() if r["group"] == name]
        result["first_by_group"][name] = dict(
            ids=[r["id"] for r in chosen],
            calls=sum(r["text"] + r["code"] for r in chosen),
            span_bytes=sum(r["text_bytes"] + r["code_bytes"] for r in chosen),
        )
    if args.expect:
        require(result == json.loads(args.expect.read_bytes()), "archive differs")
    tables["summary.json"] = encoded(result)
    for name, data in tables.items():
        path = root / name
        if path.exists():
            require(path.read_bytes() == data, f"changed output: {path}")
        else:
            with path.open("xb") as output:
                output.write(data)
    print(encoded(result).decode(), end="")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    commands = cli.add_subparsers(required=True)
    setup = commands.add_parser("prepare")
    setup.set_defaults(action=prepare)
    setup.add_argument("folder", type=Path)
    setup.add_argument("--corpus", required=True, type=Path)
    inputs = setup.add_mutually_exclusive_group()
    inputs.add_argument("--crate", type=Path, default=HERE.parent)
    inputs.add_argument("--revision")
    audit = commands.add_parser("report")
    audit.set_defaults(action=report)
    audit.add_argument("folder", type=Path)
    audit.add_argument("--match-trace", type=Path)
    audit.add_argument("--expect", type=Path)
    args = cli.parse_args()
    args.action(args)
