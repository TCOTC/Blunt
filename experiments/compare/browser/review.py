"""Compare archived Chrome captures from the Blunt checkout root."""
import json
import subprocess
import sys
from datetime import datetime
from hashlib import sha256
from pathlib import Path

lab = Path("experiments/compare").resolve()
sys.path[:0] = [str(lab / "browser"), str(lab)]
import audit
import provenance
import trace_audit
from audit import load, require


def tilde_cases(folder):
    for filename, digest in [
        ("cases.json", "bc79cc2645050eebb2ab2e15f87c9e48956f9862e7b403b78a860287cdb43a3f"),
        ("verify.json", "5517d739a7a388042100e6204cde3c64c98d7afe7187847dcfd6566e6ea72e82"),
    ]:
        data = (folder / filename).read_bytes().replace(b"\r\n", b"\n")
        require(sha256(data).hexdigest() == digest, f"tilde archive changed: {filename}")
    return [(name + ".md", md, html) for name, md, html in load(folder / "cases.json")]


def review(old, fixed, styles):
    checks = old / "documents/checks.csv"
    require(sha256(checks.read_bytes()).hexdigest() == load(old / "documents/replay.json")["checks"],
            "wrong document manifest")
    cases = audit.corpus(checks)
    require(len(cases) == 8, "expected the eight shared documents")
    updated_bridge = "fa64615fa8f5b7e618e1016d4e1271439ed0093451470b26ebc71c28a24335a2"
    builds = [
        (old, "43b0117", "2f2dcc5271664152fa678b31cecf788002fa77edf0ed96dc105e03fd7dc9b5ef",
         "de6160369cbda31b7c2ad65e2202d12045d4ce2a08e536b45652e891dbba1c27"),
        (fixed, "f8164ef", updated_bridge, "ff5d45fcf28f202c7cda0a8b6237442b146610bc0e552fdf1140e4bf0450ea30"),
        (styles, "9729c09", updated_bridge, "76a040071d0c0ba91015b8b8a76702d50d750485397a1dc4d32f3aa21a837929"),
    ]
    baseline = load(old / "browser/build.json")
    require(baseline["/study.mjs"] == "e06a6d64ab56e6be4f20fd710818e480c3ee08f01c40cd970ce950f43497f444",
            "unexpected ABI runner")
    frames = {f"trace{distance}": json.loads(subprocess.check_output(
        ["node", lab / "browser/traces/emit.mjs", str(distance), "--frames"], timeout=30))
        for distance in (64, 256)}
    require(all(len(rows) == 43 for rows in frames.values()), "wrong trace length")
    snapshots = {}
    pages = set()
    for root, revision, bridge, expected in builds:
        source = load(root / "source.json")
        checksum = source.pop("checksum")
        require(source["state"] == "complete" and source["base_commit"].startswith(revision)
                and sha256(provenance.stamp(source)).hexdigest() == checksum == expected, "wrong source receipt")
        artifacts = source["artifacts"]
        wasm = "/target/web/blunt_bg.wasm"
        build = baseline | {"/bridge.mjs": bridge, wasm: artifacts[wasm]}
        samples = frames | {"tilde": tilde_cases(root / "tilde")} if root == styles else frames
        for name in ("browser", *samples):
            folder = root / name
            provenance.check_run(folder, artifacts, datetime.fromisoformat(source["finished_at"]))
            require(load(folder / "build.json") == build, "wrong browser bundle")
            report = load(folder / "verify.json")
            page = report["page"]
            require(isinstance(page, str) and page.strip() and page not in pages, "invalid page")
            pages.add(page)
            if name == "browser":
                audit.check_all(report, cases, build)
            else:
                group = "file" if name == "tilde" else "trace"
                rows = trace_audit.inspect(report, build, samples[name], group=group)
                require(all(
                    status == "exact" or (engine not in audit.INPUTS and status == "different")
                    for _, _, engine, status, _ in rows), "unexpected trace result")
                if name == "tilde":
                    continue
            records = provenance.stamp(report["samples"])
            require(snapshots.setdefault(name, records) == records, f"{name} sample records changed")
    print("Shared Chrome samples match across builds and the tilde capture is verified")


if __name__ == "__main__":
    review(lab / "results/references", lab / "results/pulldown", lab / "results/styles")
