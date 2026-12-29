import argparse
import json
import os
import subprocess
import tomllib
from datetime import datetime, timezone
from pathlib import Path

from adapter import HERE, ROOT, RUST, WORK, digest
from browser.audit import DIGEST, load, require, unique


FILE = WORK / "source.json"
BROWSER = HERE / "browser"
TARGET = "wasm32-unknown-unknown"
WEB = {f"/target/web/{name}": BROWSER / "target/web" / name for name in ("blunt.js", "blunt_bg.wasm")}


def sources(browser):
    projects = [HERE.parent / "convert", HERE] + ([BROWSER] if browser else [])
    files = {HERE / "build.ps1", HERE / "provenance.py"}
    for project in projects:
        files.add(project / "Cargo.toml")
        files.update((project / "src").rglob("*.rs"))
        if (project / "build.rs").exists():
            files.add(project / "build.rs")
    for project in projects[1:]:
        files.add(project / "Cargo.lock")
    for base in (ROOT, HERE.parent, HERE):
        for name in ("rust-toolchain", "rust-toolchain.toml", ".cargo/config", ".cargo/config.toml"):
            if (base / name).is_file():
                files.add(base / name)
    return {p.relative_to(ROOT).as_posix(): digest(p.read_bytes().replace(b"\r\n", b"\n"))
            for p in sorted(files)}


def output(*args):
    return subprocess.check_output(args, cwd=HERE, text=True, encoding="utf-8").strip()


def tools(browser):
    rustc = os.environ.get("RUSTC") or "rustc"
    result = {"rustc": output(rustc, "-vV"), "cargo": output("cargo", "-Vv")}
    result["env"] = {name: digest(value.encode()) for name, value in os.environ.items()
                     if name in ("RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_ENCODED_RUSTFLAGS")
                     or name.startswith(("CARGO_BUILD_", "CARGO_TARGET_", "CARGO_PROFILE_RELEASE_"))}
    if browser:
        lock = tomllib.loads((BROWSER / "Cargo.lock").read_text(encoding="utf-8"))
        version, = (p["version"] for p in lock["package"] if p["name"] == "wasm-bindgen")
        result["target"] = TARGET
        result["wasm-bindgen"] = output("wasm-bindgen", "--version")
        require(result["wasm-bindgen"] == f"wasm-bindgen {version}", "wasm-bindgen differs from lock")
    return result


def products(browser):
    paths = {RUST.name: RUST}
    if browser:
        wasm = BROWSER / "target" / TARGET / "release/blunt_browser_convert.wasm"
        paths[wasm.name] = wasm
        paths.update(WEB)
    return paths


def stamp(record):
    return (json.dumps(record, indent=2, sort_keys=True) + "\n").encode()


def write(record):
    staged = FILE.with_suffix(".json.part")
    staged.write_bytes(stamp(record))
    staged.replace(FILE)


def begin(args):
    WORK.mkdir(parents=True, exist_ok=True)
    write({"state": "pending"})
    write(dict(schema=1, state="pending", started_at=datetime.now(timezone.utc).isoformat(),
               base_commit=output("git", "rev-parse", "HEAD"), browser=args.browser,
               sources=sources(args.browser), tools=tools(args.browser)))
    print(digest(FILE.read_bytes()))


def check_sources(data):
    current = sources(data["browser"])
    saved = data["sources"]
    changed = [p for p in current.keys() | saved.keys() if current.get(p) != saved.get(p)]
    require(not changed, f"source mismatch: {sorted(changed)}")


def finish(args):
    data = load(FILE)
    require(data["state"] == "pending" and digest(FILE.read_bytes()) == args.receipt, "invalid build receipt")
    browser = data["browser"]
    check_sources(data)
    require(data["tools"] == tools(browser), "toolchain changed during build")
    hashes = {name: digest(path.read_bytes()) for name, path in products(browser).items()}
    record = dict(data, state="complete", receipt=args.receipt, artifacts=hashes,
                  finished_at=datetime.now(timezone.utc).isoformat())
    write(dict(record, checksum=digest(stamp(record))))


def check_run(folder, hashes, finished):
    build = load(folder / "build.json")
    if "files" in build:
        require(build["files"][RUST.name] == hashes[RUST.name], "Rust executable differs")
        with (folder / "samples.jsonl").open(encoding="utf-8") as samples:
            first = json.loads(samples.readline(), object_pairs_hook=unique)
        require(first["checks"] == build["checks"] == digest((folder / "checks.csv").read_bytes()),
                "different session checks")
        timestamp = first["utc"]
    else:
        require(WEB.keys() <= hashes.keys() and all(build[key] == hashes[key] for key in WEB),
                "Wasm or glue differs")
        verification = load(folder / "verify.json")
        require(verification["build_sha256"] == build, "browser verification differs")
        timestamp = verification["started_at"]
    limit = finished.replace(microsecond=0) if "files" in build else finished
    require(limit <= datetime.fromisoformat(timestamp), "run predates build")


def verify(args):
    data = load(args.file)
    require(data.get("schema") == 1 and data["state"] == "complete", "unfinished or unknown build")
    checksum = data.pop("checksum")
    require(digest(stamp(data)) == checksum, "build manifest changed")
    browser = data["browser"]
    require(type(browser) is bool, "invalid target")
    finished = datetime.fromisoformat(data["finished_at"])
    started = datetime.fromisoformat(data["started_at"])
    require(started.tzinfo and finished.tzinfo and started <= finished, "invalid build interval")
    snapshot = {key: data[key] for key in ("schema", "started_at", "base_commit", "browser", "sources", "tools")}
    require(digest(stamp(dict(snapshot, state="pending"))) == data["receipt"], "build inputs changed")
    check_sources(data)
    hashes = data["artifacts"]
    paths = products(browser)
    require(paths.keys() == hashes.keys() and all(DIGEST.fullmatch(h) for h in hashes.values()),
            "incomplete artifact manifest")
    if args.local:
        require(data["tools"] == tools(browser), "local toolchain differs")
        for name, path in paths.items():
            require(hashes[name] == digest(path.read_bytes()), f"local artifact differs: {name}")
    for folder in args.run:
        check_run(folder, hashes, finished)
    print("source OK", data["base_commit"], "browser" if browser else "native")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    commands = parser.add_subparsers(required=True)
    start = commands.add_parser("begin")
    start.add_argument("--browser", action="store_true")
    start.set_defaults(action=begin)
    seal = commands.add_parser("finish")
    seal.add_argument("receipt")
    seal.set_defaults(action=finish)
    check = commands.add_parser("verify")
    check.add_argument("file", type=Path, nargs="?", default=FILE)
    check.add_argument("--local", action="store_true")
    check.add_argument("--run", action="append", type=Path, default=[])
    check.set_defaults(action=verify)
    args = parser.parse_args()
    args.action(args)
