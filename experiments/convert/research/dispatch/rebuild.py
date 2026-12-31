"""Reconstruct one archived first-pass experiment and check its results without timing."""
import argparse
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import pairs
from source_identity import ROOT, git, tracked

BASELINE = "f8164ef81051206155d2661d4c9b4e919fdfcd15"
PREFIX = Path("experiments/convert")
RESULTS = HERE.parent / "results"


def restore(name, folder):
    saved = RESULTS / name
    build = json.loads((saved / "ab/build.json").read_bytes())
    paths = ["src", "Cargo.toml", "Cargo.lock", "examples/verification/spec.rs", "research/documents.tsv"]
    sources = tracked(BASELINE, [(PREFIX / p).as_posix() for p in paths], "converter")
    folder.mkdir(parents=True, exist_ok=False)
    for side in ("baseline", "candidate"):
        crate = folder / side
        for path, data in sources.items():
            file = crate / Path(path).relative_to(PREFIX)
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(data.replace(b"\r\n", b"\n"))
        if side == "candidate":
            git("-c", "core.autocrlf=false", "apply", "--directory=" + crate.relative_to(ROOT).as_posix(),
                str(saved / f"{name}.patch"))
        if pairs.tree(crate / "src") != build["source"][side]:
            raise ValueError(f"{side}: source mismatch")
        if pairs.digest(crate / "Cargo.lock") != build["lock"]:
            raise ValueError(f"{side}: lock mismatch")
    print("source OK", name, folder, flush=True)


def run(folder, cases):
    expected = json.loads((RESULTS / "inline/receipt.json").read_bytes())["files"]
    inputs = {path.removeprefix("cases/"): digest for path, digest in expected.items() if path.startswith("cases/")}
    if pairs.tree(cases) != inputs:
        raise ValueError("wrong frozen cases")
    if pairs.digest(folder / "baseline/Cargo.lock") != pairs.digest(HERE.parent.parent / "Cargo.lock"):
        raise ValueError("rebuild requires archived dependencies")
    flags, _ = pairs.compiler()
    libraries = []
    for side in ("baseline", "candidate"):
        lib = folder / f"lib{side}.rlib"
        subprocess.run([*flags, "--crate-type=rlib", "--crate-name", side, "-o", lib,
                        folder / side / "src/lib.rs"], check=True)
        libraries.extend(["--extern", f"{side}={lib}"])
        exe = folder / f"{side}-tests.exe"
        subprocess.run([*flags, "--test", HERE / "historical.rs", "--extern", f"blunt_convert={lib}",
                        "-o", exe], check=True)
        subprocess.run([exe, "--include-ignored", "--test-threads=1"], check=True)
    exe = folder / "panel.exe"
    subprocess.run([*flags, *libraries, HERE / "panel.rs", "-o", exe], check=True)
    subprocess.run([exe, cases], check=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("version", choices=["roots", "split", "replay"])
    cli.add_argument("out", type=Path, help="new directory inside the checkout")
    cli.add_argument("--cases", type=Path, help="also build and compare, using inline_trace's cases directory")
    args = cli.parse_args()
    target = args.out.resolve()
    if not target.is_relative_to(ROOT):
        cli.error("out must be inside the checkout")
    restore(args.version, target)
    if args.cases:
        run(target, args.cases)
