import argparse
import csv
import io
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent))
from source_identity import digest, git, tracked

BASE = "43b011736e19c604a395a7c6b5eeaccd314d1c0b"
CRATE = "experiments/convert"
MANIFEST = "research/documents.tsv"
PATHS = ("src", "Cargo.toml", "Cargo.lock", "examples/verification/spec.rs", MANIFEST)
SPEC = "257c41ad946f7a1414a499aca402a1aa8fdac3678532266611348c1cf54f4b80"
EXPECTED = {
    "src/lib.rs": "83ae04b07f116a699b8c5b8cb0109aec1f392c5594f48f6fa5d412adcebed907",
    "src/simple.rs": "73e3ed7cf0f56c9f16137ff50fc6d9fa79812d2ddbd566bb9107de1680ae14cf",
}


def lf(data):
    return data.replace(b"\r\n", b"\n")


def create(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as file:
        file.write(data)


def fixtures(folder, corpus, spec, manifest):
    if spec:
        data = lf(spec.read_bytes())
        if digest(data) != SPEC:
            raise ValueError(f"unexpected CommonMark spec: {spec}")
        create(folder / ".tmp/commonmark-spec/spec.txt", data)
    if corpus:
        for row in csv.DictReader(io.StringIO(manifest.decode()), delimiter="\t"):
            name = row["id"] + ".md"
            data = (corpus / "inputs" / name).read_bytes()
            if len(data) != int(row["bytes"]) or digest(data) != row["sha256"].lower():
                raise ValueError(f"unexpected frozen input: {name}")
            create(folder / "inputs" / name, data)


def prepare(folder, corpus, spec):
    if not folder.is_relative_to(ROOT / ".tmp") or folder == ROOT / ".tmp":
        raise ValueError("choose a fresh subdirectory of .tmp")
    files = tracked(BASE, [f"{CRATE}/{path}" for path in PATHS], "list-restart")
    original = {name.removeprefix(CRATE + "/"): data for name, data in files.items()}
    patched = EXPECTED.keys() | {"src/simple/tests.rs"}
    tests = {
        "src/simple/tests/restart.rs": "restart.rs",
        "src/simple/tests/restart/proof.rs": "proof.rs",
    }
    folder.mkdir(parents=True)
    project = folder / CRATE
    for name, data in original.items():
        create(project / name, lf(data) if name in patched else data)
    fixtures(folder, corpus, spec, original[MANIFEST])

    patch = lf((HERE / "list.patch").read_bytes())
    directory = project.relative_to(ROOT).as_posix()
    git("-c", "core.autocrlf=false", "apply", "--whitespace=error", f"--directory={directory}", "-", data=patch)
    for target, name in tests.items():
        create(project / target, lf((HERE / name).read_bytes()))

    baseline = {name: digest(data) for name, data in original.items()}
    current = {
        path.relative_to(project).as_posix(): digest(path.read_bytes())
        for path in sorted(project.rglob("*")) if path.is_file()
    }
    changed = {name for name in baseline.keys() | current.keys() if baseline.get(name) != current.get(name)}
    if changed != patched | tests.keys():
        raise ValueError(f"unexpected set of changes: {sorted(changed)}")
    for name, expected in EXPECTED.items():
        if digest(lf((project / name).read_bytes())) != expected:
            raise ValueError(f"source mismatch: {name}")
    identity = {
        "commit": BASE,
        "original": baseline,
        "candidate": current,
        "patch": digest(patch),
        "spec": SPEC if spec else None,
        "corpus": baseline[MANIFEST] if corpus else None,
    }
    create(folder / "identity.json", (json.dumps(identity, indent=2, sort_keys=True) + "\n").encode())
    print(project / "Cargo.toml")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--corpus", type=Path)
    parser.add_argument("--spec", type=Path)
    args = parser.parse_args()
    prepare(args.folder.resolve(), args.corpus, args.spec)
