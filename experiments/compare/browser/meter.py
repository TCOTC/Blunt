import argparse
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import machine


def record(path, seconds):
    end = time.monotonic() + seconds
    with path.open("x", encoding="ascii", newline="\n") as stream:
        while time.monotonic() < end:
            start = time.time()
            cpu = machine.load(0.30)
            print(f"{start:.4f},{time.time():.4f},{cpu}", file=stream, flush=True)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("path", type=Path)
    cli.add_argument("--seconds", type=int, default=120)
    args = cli.parse_args()
    if args.seconds < 1:
        cli.error("positive observation period required")
    record(args.path, args.seconds)
