import argparse
import csv
import io
import json
import os
import runpy
import shutil
import tarfile
import tomllib
from pathlib import Path

from source_identity import digest, read

HERE = Path(__file__).resolve().parent / "reference_trace"
EXPERIMENTS = HERE.parents[2]
CONVERT = EXPERIMENTS / "convert"
COMPARE = EXPERIMENTS / "compare"
CACHE = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache/index.crates.io-1949cf8c6b5b557f"
PARSER = "pulldown-cmark-0.13.6"
COUNTER = "allocation-counter-0.8.1"
VCS = {
    PARSER: "014b61d38d235f382935bb676bab872b7680afa2",
    COUNTER: "97fedeb4fcc7d307461f2b643d6dcf29bc3a5a9e",
}


def replace(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected unique source anchor: {old!r}")
    return text.replace(old, new)


def write(path, text):
    path.write_text(text, encoding="utf-8", newline="\n")


def unpack(cache, vendor, lock, crate):
    package, = [p for p in tomllib.loads(lock)["package"] if f"{p['name']}-{p['version']}" == crate]
    data = (cache / f"{crate}.crate").read_bytes()
    if digest(data) != package["checksum"]:
        raise ValueError(f"bad archive checksum: {crate}")
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        if any(not m.name.startswith(crate + "/") or not (m.isfile() or m.isdir()) for m in archive):
            raise ValueError(f"unexpected archive entry: {crate}")
        archive.extractall(vendor, filter="data")
    vcs = json.loads((vendor / crate / ".cargo_vcs_info.json").read_bytes())
    if vcs["git"]["sha1"] != VCS[crate]:
        raise ValueError(f"wrong source: {crate}")
    fields = f'source = "{package["source"]}"\nchecksum = "{package["checksum"]}"\n'
    return replace(lock, fields, "")


def instrument(vendor):
    counter = vendor / COUNTER / "src/lib.rs"
    write(counter, counter.read_text(encoding="utf-8") + """
pub fn read_current_measurement() -> AllocationInfo {
    allocator::ALLOCATIONS.with_borrow(|stack| {
        assert_eq!(stack.depth, 1);
        stack.elements[stack.depth as usize]
    })
}
""")
    parser = vendor / PARSER
    manifest = parser / "Cargo.toml"
    write(manifest, manifest.read_text(encoding="utf-8") + '\n[dependencies.allocation-counter]\nversion = "=0.8.1"\n')
    src = parser / "src"
    shutil.copyfile(HERE / "observe.rs", src / "observe.rs")
    lib = src / "lib.rs"
    write(lib, lib.read_text(encoding="utf-8") + "\npub mod observe;\n")
    tree = src / "tree.rs"
    text = tree.read_text(encoding="utf-8")
    text = replace(text, "        Tree {\n            nodes,", "        let tree = Tree {\n            nodes,")
    text = replace(text, "            cur: None,\n        }\n    }", """            cur: None,
        };
        tree.observe("init");
        tree
    }

    pub(crate) fn observe(&self, stage: &'static str) {
        crate::observe::capture(
            stage,
            self.nodes.len(),
            self.nodes.capacity(),
            std::mem::size_of::<Node<T>>(),
            self.spine.capacity() * std::mem::size_of::<TreeIndex>(),
        );
    }""")
    text = replace(text, "        self.nodes.push(Node {", """        let full = this == self.nodes.capacity();
        if full { self.observe("before"); }
        self.nodes.push(Node {""")
    text = replace(text, "        TreeIndex::new(this)\n", """        if full { self.observe("after"); }
        TreeIndex::new(this)
""")
    write(tree, text)
    first = src / "firstpass.rs"
    ending = "        (self.tree, self.allocs)\n"
    write(first, replace(first.read_text(encoding="utf-8"), ending, '        self.tree.observe("first_pass");\n' + ending))


def fixture(project):
    source, html = runpy.run_path(str(COMPARE / "corpus.py"))["cases"]()["references"]
    with (COMPARE / "results/containers/html/checks.csv").open(encoding="utf-8", newline="") as file:
        row, = [r for r in csv.DictReader(file) if r["case"] == "references" and r["engine"] == "blunt"]
    if (row["status"], row["error"], row["input_sha256"], row["expected"], row["actual"]) != (
            "exact", "", digest(source.encode()), digest(html.encode()), digest(html.encode())):
        raise ValueError("generator does not match the archived reference case")
    write(project / "fixture.md", source)
    write(project / "fixture.html", html)


def stage(folder, cache, source):
    files = read(source)
    folder.mkdir(parents=True)
    project, vendor = folder / "convert", folder / "vendor"
    project.mkdir()
    vendor.mkdir()
    fixture(project)
    lock = (CONVERT / "Cargo.lock").read_text(encoding="utf-8")
    for crate in (PARSER, COUNTER):
        lock = unpack(cache, vendor, lock, crate)
    anchor = 'name = "pulldown-cmark"\nversion = "0.13.6"\ndependencies = [\n'
    write(project / "Cargo.lock", replace(lock, anchor, anchor + ' "allocation-counter",\n'))
    instrument(vendor)
    for name, data in files.items():
        target = project / "src" / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    manifest = (CONVERT / "Cargo.toml").read_text(encoding="utf-8")
    write(project / "Cargo.toml", manifest + f"""
[workspace]

[patch.crates-io]
allocation-counter = {{ path = "../vendor/{COUNTER}" }}
pulldown-cmark = {{ path = "../vendor/{PARSER}" }}
""")
    (project / "examples").mkdir()
    shutil.copyfile(HERE / "reference_trace.rs", project / "examples/reference_trace.rs")
    print(project)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--cache", type=Path, default=CACHE)
    cli.add_argument("folder", type=Path)
    cli.add_argument("--source", default="4cac2cc")
    args = cli.parse_args()
    stage(args.folder, args.cache, args.source)
