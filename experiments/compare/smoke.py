import argparse
import os
import re
import subprocess
import sys
import threading

from adapter import ENGINES, WORK, Engine, command
from semantics import signature


SOURCE = "按 `Esc` 返回 [目录](/index)。\r\n\r\nOK".encode()
EXPECTED = '<p>按 <code>Esc</code> 返回 <a href="/index">目录</a>。</p>\n<p>OK</p>\n'.encode()
CHECKS = {
    "batch": SOURCE,
    "eof": b"",
    "count": SOURCE,
    "restore": b"~~~txt\r\nx\n",
    "utf8": b"A\xffB",
    "scheme": b"[title](z:z)\n",
}


class StrictEngine(Engine):
    def reply(self):
        line = super().reply()
        if not re.fullmatch(rb"OK [0-9]{1,4}|ERR [a-zA-Z0-9_]+|[0-9]+ [0-9]+", line):
            raise ValueError(f"invalid reply {line[:96]!r}")
        return line


def check(proc, case):
    runner = StrictEngine(proc)
    rejection = {"utf8": ("utf8", "input"), "scheme": ("Destination",)}.get(case)
    if rejection:
        if runner.error not in rejection:
            raise ValueError(f"expected {rejection}, got {runner.error!r}, {runner.html[:80]!r}")
    elif runner.error:
        raise ValueError(f"unexpected {runner.error!r}")
    elif case == "eof":
        if runner.html:
            raise ValueError(f"expected empty HTML, got {runner.html[:80]!r}")
        runner.batch(4)
    elif case == "restore":
        if runner.html != b'<pre><code class="language-txt">x\n</code></pre>\n':
            raise ValueError(f"unexpected fence HTML {runner.html[:120]!r}")
        runner.batch(1)
        runner.batch(2)
    else:
        if signature(runner.html) != signature(EXPECTED):
            raise ValueError(f"unexpected HTML {runner.html[:120]!r}")
        runner.batch(2)
        if case == "batch":
            proc.stdin.write(b"3\r\n")
            proc.stdin.flush()
            elapsed, size = map(int, runner.reply().split())
            if elapsed <= 0 or size != 3 * len(runner.html):
                raise ValueError(f"batch {elapsed} {size}")
            proc.stdin.write(b"0\ninvalid\n")
        elif case == "count":
            proc.stdin.write(b"+1\n")
            proc.stdin.flush()
            if runner.reply() != b"ERR count":
                raise ValueError("signed count accepted or wrong error")
    proc.stdin.close()
    trailer = proc.stdout.read(1)
    if trailer:
        raise ValueError(f"trailing output {trailer!r}")
    expected_exit = int(bool(rejection) or case == "count")
    code = proc.wait(timeout=2)
    if code != expected_exit:
        raise ValueError(f"exit {code}, expected {expected_exit}")


def probe(engine, case, path, timeout):
    args = [*command(engine), engine, path.name]
    with subprocess.Popen(
        args, cwd=path.parent, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    ) as proc:
        expired = threading.Event()

        def stop():
            expired.set()
            proc.kill()

        watchdog = threading.Timer(timeout, stop)
        watchdog.start()
        try:
            check(proc, case)
        finally:
            watchdog.cancel()
            watchdog.join()
            if proc.poll() is None:
                proc.kill()
            if expired.is_set():
                raise TimeoutError(f"process exceeded {timeout}s")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--engines", nargs="+", choices=ENGINES, default=ENGINES)
    parser.add_argument("--timeout", type=int, choices=range(1, 31), default=6, metavar="SECONDS")
    parser.add_argument("--max-errors", type=int, choices=range(1, 51), default=8, metavar="N")
    args = parser.parse_args()
    os.environ["GOMAXPROCS"] = "1"
    folder = WORK / "protocol"
    folder.mkdir(parents=True, exist_ok=True)
    errors = 0
    checked = 0
    for case, source in CHECKS.items():
        path = folder / f"{case}.md"
        path.write_bytes(source)
        for engine in dict.fromkeys(args.engines):
            if (case == "scheme" and engine != "blunt") or (case == "restore" and engine != "lute"):
                continue
            checked += 1
            try:
                probe(engine, case, path, args.timeout)
            except (OSError, RuntimeError, ValueError, subprocess.SubprocessError) as error:
                errors += 1
                print(engine, case, str(error)[:240], file=sys.stderr, flush=True)
                if errors >= args.max_errors:
                    return 1
    print(f"checked={checked} errors={errors}")
    return int(errors != 0)


if __name__ == "__main__":
    sys.exit(main())
