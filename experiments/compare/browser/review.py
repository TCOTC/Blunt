"""Compare the two archived Chrome captures from the Blunt checkout root."""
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


def review(old, fixed):
    checks = old / "documents/checks.csv"
    require(sha256(checks.read_bytes()).hexdigest() == load(old / "documents/replay.json")["checks"],
            "wrong document manifest")
    cases = audit.corpus(checks)
    require(len(cases) == 8, "expected the eight shared documents")
    builds = [
        (old, "43b0117", "2f2dcc5271664152fa678b31cecf788002fa77edf0ed96dc105e03fd7dc9b5ef"),
        (fixed, "f8164ef", "fa64615fa8f5b7e618e1016d4e1271439ed0093451470b26ebc71c28a24335a2"),
    ]
    baseline = load(old / "browser/build.json")
    require(baseline["/study.mjs"] == "e06a6d64ab56e6be4f20fd710818e480c3ee08f01c40cd970ce950f43497f444",
            "unexpected ABI runner")
    frames = {f"trace{distance}": json.loads(subprocess.check_output(
        ["node", lab / "browser/traces/emit.mjs", str(distance), "--frames"], timeout=30))
        for distance in (64, 256)}
    snapshots = {}
    pages = set()
    for root, revision, bridge in builds:
        source = load(root / "source.json")
        checksum = source.pop("checksum")
        require(source["state"] == "complete" and source["base_commit"].startswith(revision)
                and sha256(provenance.stamp(source)).hexdigest() == checksum, "wrong source receipt")
        artifacts = source["artifacts"]
        wasm = "/target/web/blunt_bg.wasm"
        build = baseline | {"/bridge.mjs": bridge, wasm: artifacts[wasm]}
        for name in ("browser", *frames):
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
                rows = trace_audit.inspect(report, build, frames[name])
                require(len(frames[name]) == 43 and all(
                    status == "exact" or (engine not in audit.INPUTS and status == "different")
                    for _, _, engine, status, _ in rows), "unexpected trace result")
            records = provenance.stamp(report["samples"])
            require(snapshots.setdefault(name, records) == records, f"{name} sample records changed")
    print("Chrome sample records match across both builds")


if __name__ == "__main__":
    review(lab / "results/references", lab / "results/pulldown")
