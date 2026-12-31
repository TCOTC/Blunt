import argparse
import json
import re
from pathlib import Path

import adapter
import bench
import document_audit as audit
import paired_docs
import provenance
import recover
import semantics
from browser.audit import load, require


def escape(data):
    return data.replace(b"&", b"&amp;").replace(b"<", b"&lt;").replace(b">", b"&gt;")


DIV_LINES = {
    "030": (128, 138, 140, 150, 152, 162, 211, 227, 229, 245, 247, 263),
    "031": (182, 193, 195, 206, 208, 219, 250, 266, 268, 284, 286, 302),
}


def check_div(key, source, data, expected):
    tags = (b'<div lang="ja">', b'</div>', b'<div lang="zh-Hans-CN">', b'</div>',
            b'<div lang="ko">', b'</div>') * 2
    lines = source.split(b"\n")
    indexes = [i for i, line in enumerate(lines) if line in tags]
    require(tuple(i + 1 for i in indexes) == DIV_LINES[key] and
            all(lines[i - 1] == lines[i + 1] == b"" for i in indexes) and
            tuple(lines[i] for i in indexes) == tags, f"{key}: source div boundaries")
    html = data.split(b"\n")
    offsets = [i for i, line in enumerate(html) if line in tags]
    require(tuple(html[i] for i in offsets) == tags, f"{key}: output div order")
    at = audit.first_range(expected, data)["first_byte"]
    require(at == sum(len(line) + 1 for line in html[:offsets[0]]) + 1
            and expected[at:at + 1] == b"p" and data[at:at + 1] == b"d", f"{key}: first residual")
    for i in offsets:
        html[i] = b"<p>" + escape(html[i]) + b"\n</p>"
    changed = b"\n".join(html)
    result = dict(source_lines=DIV_LINES[key], html_lines=[i + 1 for i in offsets],
                  first_pair="p_vs_d", adjusted_sha256=adapter.digest(changed),
                  match="full" if changed == expected else "residual")
    if changed != expected:
        result["residual_at"] = audit.first_range(expected, changed)["first_byte"]
    return result


def explain(key, source, expected, actual, evidence, *, div=False):
    result = {}
    try:
        right = semantics.signature(actual)
    except ValueError as exc:
        reason = str(exc)
        result["limit"] = next((label for pattern, label in (
            ("unknown markup at ", "markup"), ("unexpected dl inside ", "dl"),
            ("duplicate or unknown attribute lang", "lang"),
            ("duplicate or unknown attribute width", "width"),
            ("duplicate or unknown attribute target", "target"),
        ) if reason.startswith(pattern)), "other")
    else:
        i = evidence["token"]
        a, b = semantics.signature(expected)[i], right[i]
        if a == ("#", "\n") and b[0] == "/p":
            result["signature_pair"] = "lf_vs_end_p"
        elif a[0] == b[0] == "#" and a[1] == "\n" + b[1]:
            result["signature_pair"] = "leading_lf"

    source = source.replace(b"\r\n", b"\n")
    data = actual
    edits = []
    for raw in re.split(rb"\n[ \t]*\n", source):
        block = raw.strip(b"\n")
        if not block.lstrip(b" ").startswith((b"<!-- ", b"<dl>", b"</dd>", b'<p align',
                                             b"<details>", b"</details>", b"<summary>")):
            continue
        chunk = block + b"\n"
        if chunk in data:
            data = data.replace(chunk, b"<p>" + escape(chunk) + b"</p>\n")
            edits.append("comment" if block.startswith(b"<!--") else "raw_block")
    span = rb'<span lang="(?:ja|ko|zh-Hans-CN)">|</span>'
    if re.search(span, source):
        data, changes = re.subn(span, lambda m: escape(m[0]), data)
        if changes:
            edits.append("span")
    if b"<br>" in source:
        data, changes = re.subn(rb"<br>\n?", b"<br />\n", data)
        if changes:
            edits.append("br_lf")
    result["transform"] = sorted(set(edits))
    result["match"] = "full" if data == expected else "residual"
    if data != expected:
        result["residual_at"] = audit.first_range(expected, data)["first_byte"]
    if div:
        require(result["transform"] == ["span"] and result["match"] == "residual", f"{key}: first method")
        result["div_check"] = check_div(key, source, data, expected)
    return result


def replay(path, key, group, *, div=False):
    ref = group["blunt"]
    spec = dict(bytes=ref["bytes"], sha256=ref["input_sha256"].upper())
    policy = ref["expected_rejection"]
    output = dict(id=key, input_sha256=ref["input_sha256"])
    expected = None
    for engine in ("blunt", "pulldown"):
        require(audit.frozen_input(path, spec) == "verified", f"{key}: input drift")
        evidence, html = audit.render(path, engine, policy, ref["h1"], expected)
        for field in audit.COLUMNS[audit.COLUMNS.index("status"):]:
            require(str(evidence.get(field, "")) == group[engine][field], f"{key} {engine}: {field} drift")
        output[engine] = evidence.get("error") or evidence["actual_sha256"]
        if engine == "blunt":
            expected = html
    require(audit.frozen_input(path, spec) == "verified", f"{key}: input changed")
    if policy:
        require(policy == "Destination" and evidence["status"] == "accepted", f"{key}: policy drift")
        output["status"] = "rejected_vs_accepted"
    else:
        output.update({k: v for k, v in evidence.items() if k not in ("actual_sha256", "out", "h1_match")})
        output.update(explain(key, path.read_bytes(), expected, html, evidence, div=div))
    return output


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("--inputs", type=Path, required=True)
    cli.add_argument("--session", type=Path, required=True)
    cli.add_argument("--follow-up", type=Path, metavar="FIRST_JSON")
    args = cli.parse_args()
    inputs = args.inputs.resolve()
    folder = adapter.HERE / "results/coverage"
    docs, digest = paired_docs.coverage(folder)
    plan, checks = paired_docs.plan(docs, digest, "pulldown")
    build = bench.build_id(plan["engines"])
    config = load(args.session / "build.json")
    source = load(args.session / "source.json")
    checksum = source.pop("checksum")
    require(source["state"] == "complete" and adapter.digest(provenance.stamp(source)) == checksum
            and source["artifacts"][adapter.RUST.name] == build["files"][adapter.RUST.name], "binary drift")
    require(load(args.session / "replay.json") == dict(plan, build=bench.session_id(build))
            and (args.session / "checks.csv").read_bytes() == checks
            and config == dict(build, core=config["core"], rounds=2, checks=plan["checks"]), "session drift")
    bench.machine.isolate(config["core"])
    output = dict(coverage_sha256=digest, manifest_sha256=recover.MANIFEST_HASH.lower(),
                  source_checksum=checksum, revision=source["base_commit"], session=bench.session_id(config),
                  executable_sha256=build["files"][adapter.RUST.name], differences=[], policy=[])
    if args.follow_up:
        first = load(args.follow_up)
        require(all(first[k] == v for k, v in output.items() if k not in ("differences", "policy")),
                "different initial run")
        expected = [k for k, g in docs.items() if k not in plan["ids"] and not g["blunt"]["expected_rejection"]]
        require([r["id"] for r in first["differences"]] == expected
                and [r["id"] for r in first["policy"]] == ["050"], "incomplete initial run")
        previous = [r for r in first["differences"] if r["match"] == "residual"]
        require([r["id"] for r in previous] == list(DIV_LINES), "initial residual set")
        output["scope"] = "div_only"
        output["first_sha256"] = adapter.digest(args.follow_up.read_bytes())
        for original in previous:
            key = original["id"]
            row = replay(inputs / f"{key}.md", key, docs[key], div=True)
            require({k: v for k, v in row.items() if k != "div_check"} == original, f"{key}: initial result")
            output["differences"].append(row)
    else:
        for key, group in docs.items():
            if key in plan["ids"]:
                continue
            target = output["policy" if group["blunt"]["expected_rejection"] else "differences"]
            target.append(replay(inputs / f"{key}.md", key, group))
        require(len(output["differences"]) == 17 and [r["id"] for r in output["policy"]] == ["050"],
                "cohort changed")
    require(bench.build_id(plan["engines"]) == build and paired_docs.coverage(folder)[1] == digest,
            "build or archive changed")
    print(json.dumps(output, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
