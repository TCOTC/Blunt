import argparse
from pathlib import Path

from adapter import start


def verify(folder):
    paths = sorted(folder.glob("*.md"))
    if not paths or {p.stem for p in paths} != {p.stem for p in folder.glob("*.html")}:
        raise ValueError(f"{folder}: Markdown and HTML frames must match")
    for path in paths:
        expected = path.with_suffix(".html").read_bytes()
        with start("blunt", path) as runner:
            if runner.error:
                raise ValueError(f"{path.stem}: {runner.error}")
            actual = runner.html
        if actual != expected:
            offset = next((i for i, (a, b) in enumerate(zip(actual, expected)) if a != b),
                          min(len(actual), len(expected)))
            raise ValueError(f"{path.stem}: first difference at byte {offset}")
    return len(paths)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    print("Blunt native OK", verify(args.folder))
