import csv

from adapter import ROOT
from recover import MANIFEST, git_source, matches

COMMON = ("001", "004", "005", "033")
BOUNDARIES = ("009", "034")
FROZEN = ROOT / ".tmp/verify-round/bulk_verify/inputs"


def sources(ids: tuple[str, ...] = COMMON) -> dict[str, tuple[str, str]]:
    with (ROOT / MANIFEST).open(encoding="utf-8", newline="") as file:
        rows = {}
        for row in csv.DictReader(file, delimiter="\t"):
            if row["id"] in rows:
                raise ValueError(f"duplicate document {row['id']}")
            rows[row["id"]] = row
    result = {}
    for key in ids:
        row = rows[key]
        if key not in COMMON + BOUNDARIES or row["stage"] != "ok" or not row["h1"]:
            raise ValueError(f"unsupported sample {key}")
        path = FROZEN / f"{key}.md"
        data = path.read_bytes() if path.is_file() else git_source(row)
        if not matches(row, data):
            raise ValueError(f"input mismatch {key}")
        result[f"doc_{key}"] = data.decode("utf-8"), row["h1"]
    return result
