from __future__ import annotations

import argparse
import csv
import hashlib
import subprocess
import sys
from pathlib import Path
from zipfile import BadZipFile, ZipFile

from adapter import ROOT

MANIFEST = Path("experiments/convert/research/documents.tsv")
FIELDS = ("id", "path", "bytes", "sha256", "revision")
MANIFEST_HASH = "8C4101CF623ACFB7EB6556CE79006FFC61CA0370F8A63DCC6AA28468BFC9A68E"
GO_PREFIX = ".tmp/inline-lab/gomod/"


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest().upper()


def records() -> tuple[list[dict[str, str]], bytes]:
    with (ROOT / MANIFEST).open(encoding="utf-8", newline="") as source:
        reader = csv.DictReader(source, delimiter="\t")
        required = {*FIELDS, "stage", "error", "h1"}
        if not required.issubset(reader.fieldnames or ()):
            raise ValueError(f"清单缺少必要字段 {MANIFEST}")
        rows = list(reader)
    lines = ["\t".join(FIELDS)]
    for row in rows:
        if None in row or None in row.values():
            raise ValueError(f"清单字段数量异常 {MANIFEST}")
        lines.append("\t".join(row[field] for field in FIELDS))
        if (row["stage"], row["error"]) not in {("ok", ""), ("h1", "Destination")}:
            raise ValueError(f"未知的样本状态 {row['id']}")
    manifest = ("\r\n".join(lines) + "\r\n").encode("utf-8")
    if digest(manifest) != MANIFEST_HASH:
        raise ValueError(f"原始清单摘要不匹配 {MANIFEST}")
    return rows, manifest


def matches(row: dict[str, str], data: bytes) -> bool:
    return len(data) == int(row["bytes"]) and digest(data) == row["sha256"]


def git_source(row: dict[str, str], references: Path = ROOT / ".tmp") -> bytes:
    path = row["path"]
    repo = ROOT
    if path.startswith(".tmp/"):
        _, folder, path = path.split("/", 2)
        repo = references / folder
    if not (repo / ".git").exists():
        raise FileNotFoundError(f"缺少本地仓库 {repo}")
    obj = f"{row['revision']}:{path}"
    result = subprocess.run(
        ["git", "--no-lazy-fetch", "--no-replace-objects", "cat-file", "blob", obj],
        cwd=repo,
        capture_output=True,
    )
    if result.returncode:
        reason = result.stderr.decode("utf-8", errors="replace").strip()
        raise ValueError(f"无法读取 {repo} {obj} ({reason})")
    data = result.stdout
    if matches(row, data):
        return data
    lf = data.replace(b"\r\n", b"\n")
    candidates = [lf, lf.replace(b"\n", b"\r\n")]
    if lf.endswith(b"\n"):
        candidates.append(lf[:-1] + b"\r\n")
    for candidate in candidates:
        if matches(row, candidate):
            return candidate
    raise ValueError(f"Git 原文和换行变体均不匹配 {obj}，原始 SHA-256={digest(data)}")


def module_source(row: dict[str, str], cache: Path) -> bytes:
    member = row["path"].removeprefix(GO_PREFIX)
    source = cache / member
    try:
        if not source.is_symlink() and source.stat().st_size == int(row["bytes"]):
            data = source.read_bytes()
            if matches(row, data):
                return data
        reason = f"模块源文件类型、长度或摘要不匹配 {source}"
    except OSError as error:
        reason = str(error)

    module, version = row["revision"].split("@")
    archive = cache / "cache/download/github.com" / module / "@v" / f"{version}.zip"
    try:
        with ZipFile(archive) as zip_file:
            entry = zip_file.getinfo(member)
            if entry.file_size != int(row["bytes"]):
                raise ValueError("压缩包成员长度不匹配")
            data = zip_file.read(entry)
            if not matches(row, data):
                raise ValueError("压缩包成员摘要不匹配")
            return data
    except (OSError, BadZipFile, KeyError, ValueError, RuntimeError) as error:
        raise ValueError(f"{reason}，{archive} 中的 {member} 恢复失败 ({error})") from error


def restore_inputs(output: Path, references: Path, cache: Path) -> list[dict[str, str]]:
    rows, manifest = records()
    output.mkdir(parents=True)
    folder = output / "inputs"
    folder.mkdir()
    failures = 0
    for row in rows:
        try:
            if row["path"].startswith(GO_PREFIX):
                data = module_source(row, cache)
            else:
                data = git_source(row, references)
        except (OSError, ValueError) as error:
            failures += 1
            print(f"{row['id']} {row['path']} {error}", file=sys.stderr)
            continue
        (folder / f"{row['id']}.md").write_bytes(data)
    if failures:
        raise ValueError(f"原文恢复不完整，成功 {len(rows) - failures}，失败 {failures}")
    (output / "inputs.tsv").write_bytes(manifest)
    print(f"inputs={len(rows)} sha256={digest(manifest)}")
    return rows


def render(output: Path, rows: list[dict[str, str]], executable: Path) -> None:
    folder = output / "current"
    folder.mkdir()
    rendered = 0
    for row in rows:
        if row["stage"] != "ok":
            continue
        key = row["id"]
        source = (output / "inputs" / f"{key}.md").read_bytes()
        result = subprocess.run([executable, "to-html"], input=source, capture_output=True)
        if result.returncode or result.stderr:
            detail = result.stderr.decode("utf-8", errors="replace").strip()
            raise ValueError(f"{key} 渲染失败，退出码 {result.returncode} ({detail})")
        actual = digest(result.stdout)
        if actual != row["h1"]:
            raise ValueError(f"{key} 首轮 HTML 不匹配 SHA-256={actual}")
        (folder / f"{key}.h1").write_bytes(result.stdout)
        rendered += 1
    print(f"h1={rendered}")


def main() -> int:
    parser = argparse.ArgumentParser(description="按冻结清单从本地版本恢复 Markdown 原文")
    parser.add_argument("output", type=Path, help="尚不存在的输出目录")
    parser.add_argument("--references", type=Path, default=ROOT / ".tmp", help="参考仓库父目录")
    parser.add_argument("--gomodcache", type=Path, help="含 github.com 或 cache/download 的模块目录")
    parser.add_argument("--renderer", type=Path, help="可选的本地 blunt-convert 可执行文件")
    args = parser.parse_args()
    cache = args.gomodcache or args.references / "inline-lab/gomod"
    try:
        executable = args.renderer.resolve(strict=True) if args.renderer else None
        rows = restore_inputs(args.output, args.references, cache)
        if executable:
            render(args.output, rows, executable)
    except (OSError, ValueError, csv.Error) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
