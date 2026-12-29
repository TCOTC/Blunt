import hashlib
import subprocess
import threading
from contextlib import contextmanager
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
WORK = ROOT / ".tmp/compare"
RUST = HERE.parent / "convert/target/release/blunt-compare.exe"
ENGINES = ("blunt", "pulldown", "comrak", "md4c", "cmark", "cmark-gfm", "lute", "markdown-it", "marked")
PARSERS = tuple(e + "-parse" for e in ("pulldown", "comrak", "md4c", "cmark", "cmark-gfm"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def command(engine):
    if engine in PARSERS:
        engine = engine.removesuffix("-parse")
    if engine in ("blunt", "pulldown", "comrak"):
        return [RUST]
    if engine == "lute":
        return [WORK / "lute.exe"]
    if engine in ("markdown-it", "marked"):
        return ["node", HERE / "engine.mjs"]
    if engine in ("md4c", "cmark", "cmark-gfm"):
        return [WORK / "native" / f"{engine}.exe"]
    raise ValueError(engine)


class Engine:
    def __init__(self, proc, *, parse_only=False):
        self.proc = proc
        self.parse_only = parse_only
        line = self.reply()
        if line.startswith(b"ERR "):
            if not line[4:] or any(byte < 33 or byte > 126 for byte in line[4:]):
                raise RuntimeError(f"invalid error response {line!r}")
            self.error = line[4:].decode("ascii")
            self.html = b""
            return
        tag, length = line.split()
        if tag != b"OK" or not length.isdigit() or int(length) > 32 * 1024 * 1024:
            raise RuntimeError(f"invalid initial response {line!r}")
        self.error = ""
        self.html = proc.stdout.read(int(length))
        if len(self.html) != int(length):
            raise RuntimeError("incomplete HTML")
        self.html.decode("utf-8")

    def reply(self):
        line = self.proc.stdout.readline(512)
        if not line.endswith(b"\n"):
            raise RuntimeError(f"incomplete reply from {self.proc.args!r}: {line!r}")
        return line.rstrip(b"\r\n")

    def batch(self, count):
        if self.error or count <= 0:
            raise ValueError("invalid timing request")
        self.proc.stdin.write(f"{count}\n".encode("ascii"))
        self.proc.stdin.flush()
        reply = self.reply()
        if reply.startswith(b"ERR "):
            raise RuntimeError(reply)
        fields = reply.split()
        if len(fields) != 2 or not all(field.isdigit() for field in fields):
            raise RuntimeError(f"invalid batch {reply!r}")
        elapsed, size = map(int, fields)
        if elapsed <= 0 or size != (1 if self.parse_only else len(self.html)) * count:
            raise RuntimeError(f"invalid batch {reply!r}")
        return elapsed


@contextmanager
def start(engine, path):
    args = [*command(engine), engine, path.name]
    with subprocess.Popen(args, cwd=path.parent, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        watchdog = threading.Timer(45, proc.kill)
        watchdog.start()
        try:
            runner = Engine(proc, parse_only=engine in PARSERS)
            yield runner
            if not runner.error:
                proc.stdin.write(b"0\n")
                proc.stdin.close()
            code = proc.wait(timeout=4)
            if proc.stdout.read(1):
                raise RuntimeError(f"unexpected trailing output from {engine}")
            if code != int(bool(runner.error)):
                raise RuntimeError(f"{engine} exited with {code}")
        finally:
            watchdog.cancel()
            watchdog.join()
            if proc.poll() is None:
                proc.kill()
