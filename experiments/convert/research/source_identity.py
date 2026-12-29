import argparse
import hashlib
import io
import json
import re
import subprocess
import tempfile
from pathlib import Path

import pairs


ROOT = pairs.CRATE.parents[1]
SRC = "experiments/convert/src"
DRIVER = {
    "driver": "experiments/convert/research/pairs.py",
    "probe": "experiments/convert/research/paired.rs",
    "machine": "experiments/compare/machine.py",
    "lock": "experiments/convert/Cargo.lock",
}
TEST_MODULES = {
    "simple/tests.rs": ("simple.rs", "tests"),
    "markdown/simple/coverage.rs": ("markdown/simple.rs", "coverage"),
}


def git(*args, data=None):
    return subprocess.check_output(
        ["git", "--no-lazy-fetch", "--no-replace-objects", "--no-optional-locks", *args],
        cwd=ROOT, input=data,
    )


def tracked(prefix, paths, group):
    ids = git("rev-parse", f"--disambiguate={prefix}").splitlines()
    if len(ids) != 1 or git("cat-file", "-t", ids[0].decode()).strip() != b"commit":
        raise ValueError(f"missing or ambiguous commit: {prefix}")
    commit = ids[0].decode()
    objects = {}
    for entry in git("ls-tree", "-rz", commit, "--", *paths).split(b"\0"):
        if entry:
            header, path = entry.split(b"\t", 1)
            mode, kind, oid = header.split()
            if kind != b"blob" or mode not in (b"100644", b"100755"):
                raise ValueError(f"unexpected tree entry: {entry!r}")
            objects[path.decode("utf-8")] = oid
    query = b"".join(oid + b"\n" for oid in objects.values())
    stream = io.BytesIO(git("cat-file", "--batch", data=query))
    files = {}
    for name, oid in objects.items():
        header = stream.readline().split()
        if len(header) != 3 or header[:2] != [oid, b"blob"]:
            raise ValueError(f"missing Git blob: {name}")
        files[name] = stream.read(int(header[2]))
        if stream.read(1) != b"\n":
            raise ValueError(f"truncated Git blob: {name}")
    if stream.read(1):
        raise ValueError(f"unexpected bytes after Git objects for {group}")
    print(group, "commit", commit)
    return files


def read(value, group="candidate"):
    driver = group == "driver"
    if re.fullmatch("[0-9a-fA-F]{7,40}", value):
        files = tracked(value.lower(), DRIVER.values() if driver else [SRC], group)
        if not driver:
            return {name.removeprefix(SRC + "/"): data for name, data in files.items()}
    else:
        root = Path(value).resolve(strict=True)
        print(group, "directory", root)
        if not root.is_dir() or (not driver and not any(root.glob("*.rs"))):
            raise ValueError(f"expected src directory: {root}")
        paths = (root / path for path in DRIVER.values()) if driver else root.rglob("*")
        files = {}
        for path in paths:
            if path.is_symlink() or not path.resolve().is_relative_to(root):
                raise ValueError(f"unexpected link: {path}")
            if path.is_file():
                files[path.relative_to(root).as_posix()] = path.read_bytes()
        if not driver:
            return files
    return {key: files[path] for key, path in DRIVER.items() if path in files}


def general(candidate):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for name in ("lib.rs", "simple.rs", "markdown.rs"):
            if name in candidate:
                (root / name).write_bytes(candidate[name])
        pairs.control(root)
        return candidate | {path.name: path.read_bytes() for path in root.iterdir()}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def scope(name, saved, source):
    if name == "main.rs":
        return "binary"
    if name in TEST_MODULES:
        path, module = TEST_MODULES[name]
        parent = source.get(path, b"")
        marker = f"\n#[cfg(test)]\nmod {module};\n".encode()
        if saved.get(path) == digest(parent) and marker in b"\n" + parent.replace(b"\r\n", b"\n") + b"\n":
            return "cfg(test)"
    return "release-or-mixed"


def compare(group, saved, data):
    if not saved or not all(re.fullmatch("[a-f0-9]{64}", v) for v in saved.values()):
        raise ValueError(f"invalid digest map: {group}")
    actual = data if group == "inputs" else {name: digest(raw) for name, raw in data.items()}
    mismatches = 0
    for name in sorted(saved.keys() | actual.keys()):
        expected, got = saved.get(name), actual.get(name)
        if expected == got:
            continue
        mismatches += 1
        kind = scope(name, saved, data) if group in ("baseline", "candidate") else group
        reason = "missing" if got is None else "extra" if expected is None else "changed"
        if reason == "changed" and group != "inputs":
            lf = data[name].replace(b"\r\n", b"\n")
            if expected in (digest(lf), digest(lf.replace(b"\n", b"\r\n"))):
                reason = "line-endings"
        print(group, kind, name, reason, expected or "-", got or "-", sep="\t")
    print(group, f"expected={len(saved)} actual={len(actual)} differences={mismatches}")
    return mismatches


def replay_eol(group, saved, files):
    restored = dict(files)
    for name in sorted(files.keys() & saved.keys()):
        raw = files[name]
        if digest(raw) == saved[name]:
            continue
        lf = raw.replace(b"\r\n", b"\n")
        forms = {"LF": lf, "CRLF": lf.replace(b"\n", b"\r\n")}
        if lf.endswith(b"\n"):
            forms["final-CRLF"] = lf[:-1] + b"\r\n"
        for style, content in forms.items():
            if digest(content) == saved[name]:
                print(group, name, "reconstructed", style, saved[name], sep="\t")
                restored[name] = content
                break
    return restored


def main(argv=None):
    cli = argparse.ArgumentParser(description="Compare original paired source digests with Git or local bytes.")
    cli.add_argument("archive", type=Path)
    cli.add_argument("--source", required=True, help="candidate commit hash or src directory")
    cli.add_argument("--before", help="baseline commit hash or src directory")
    cli.add_argument("--driver", required=True, help="driver commit hash or repository root")
    cli.add_argument("--inputs", type=Path, help="existing paired inputs directory")
    cli.add_argument("--replay-eol", action="store_true", help="reconstruct LF, CRLF or final CRLF source bytes by exact digest")
    cli.add_argument("--build-only", action="store_true", help="check a prepared build without sampling records")
    args = cli.parse_args(argv)
    if args.build_only:
        print("build only: sampling records not checked")
    else:
        pairs.review(args.archive)
    config = json.loads((args.archive / "build.json").read_bytes())
    saved = config["source"]
    if set(saved) != {"baseline", "candidate", "inputs"}:
        raise ValueError("unexpected source manifest")
    candidate = read(args.source)
    if config["control"] == "snapshot" and args.before:
        baseline = read(args.before, "baseline")
    elif config["control"] == "general" and not args.before:
        baseline = general(candidate)
    else:
        cli.error("snapshot requires --before; general derives its own baseline")
    driver = {key: config[key] for key in DRIVER}
    errors = 0
    for group, expected, files in (
        ("baseline", saved["baseline"], baseline),
        ("candidate", saved["candidate"], candidate),
        ("driver", driver, read(args.driver, "driver")),
    ):
        if args.replay_eol:
            files = replay_eol(group, expected, files)
        errors += compare(group, expected, files)
    if args.inputs is None:
        print("inputs not checked")
    else:
        if not args.inputs.is_dir():
            raise ValueError(f"expected paired inputs: {args.inputs}")
        errors += compare("inputs", saved["inputs"], pairs.tree(args.inputs))
    return int(errors > 0)


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError, KeyError, subprocess.CalledProcessError) as error:
        raise SystemExit(str(error)) from error
