"""Shared harness for the native compiler integration tests.

The suite drives the compiler executable through its public command line, so
it has no dependency on the language the compiler is written in. Set TICK to
the compiler executable to test; the default is build/tick.
"""

import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
COMPILER = Path(os.environ.get("TICK", ROOT / "build" / "tick")).resolve()
STDLIB = ROOT / "stdlib"

_SCRATCH = []
_DIAG = re.compile(rb"error\[([A-Za-z0-9_]+)\]")


class Skip(Exception):
    pass


def require_compiler():
    if not COMPILER.is_file():
        raise SystemExit(f"compiler not found at {COMPILER}; run sh bootstrap/bootstrap.sh")


def base_env(extra=None):
    env = os.environ.copy()
    env["TICK_STDLIB"] = str(STDLIB)
    env["LC_ALL"] = "C"
    if extra:
        env.update(extra)
    return env


class Scratch:
    def __init__(self, source=None):
        self.path = Path(tempfile.mkdtemp(prefix="tick-test-"))
        _SCRATCH.append(self.path)
        if source is not None:
            self.write("main.tk", source)

    def write(self, name, content):
        target = self.path / name
        target.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(content, bytes):
            target.write_bytes(content)
        else:
            target.write_text(content)
        return target

    def build_command(self, name, options=(), env=None):
        return (
            [str(COMPILER), "build", "main.tk", "-o", name, *options],
            self.path,
            base_env(env),
        )

    def build(self, name, options=(), env=None, expect_success=True):
        argv, cwd, environ = self.build_command(name, options, env)
        result = subprocess.run(argv, cwd=cwd, env=environ, capture_output=True, timeout=60)
        if expect_success and result.returncode != 0:
            raise AssertionError(
                f"build {name} {list(options)} failed: {diagnostics(result)}"
            )
        return result

    def build_binary(self, name, options=(), env=None):
        self.build(name, options, env)
        return self.path / name

    def run_tick(self, args, env=None, cwd=None, stdin=None):
        return subprocess.run(
            [str(COMPILER), *args],
            cwd=cwd or self.path,
            env=base_env(env),
            timeout=60,
            input=stdin,
            capture_output=True,
        )


def cleanup_all():
    while _SCRATCH:
        shutil.rmtree(_SCRATCH.pop(), ignore_errors=True)


def run_with_input(executable, stdin=b"", cwd=None, env=None):
    environ = base_env(env)
    return subprocess.run(
        [str(executable)],
        cwd=cwd,
        env=environ,
        input=stdin,
        timeout=60,
        capture_output=True,
    )


def assert_run(executable, code, stdout, stdin=b""):
    result = run_with_input(executable, stdin)
    if result.returncode != code:
        raise AssertionError(
            f"{executable}: exit {result.returncode}, expected {code}; "
            f"stderr={result.stderr!r}"
        )
    if result.stdout != stdout:
        raise AssertionError(
            f"{executable}: stdout {result.stdout!r}, expected {stdout!r}"
        )
    if result.stderr != b"":
        raise AssertionError(f"{executable}: unexpected stderr {result.stderr!r}")


def diagnostics(result):
    """Decode the diagnostic text of a compiler run.

    The compiler currently writes diagnostics on standard output; read both
    streams so the suite does not depend on that choice.
    """
    return (result.stdout + result.stderr).decode(errors="replace")


def check_source(source, path="main.tk"):
    """Run `tick check` on a standalone source; return (status, diagnostic id, text)."""
    scratch = Scratch(source)
    result = scratch.run_tick(["check", path])
    text = diagnostics(result)
    match = _DIAG.search(result.stdout + result.stderr)
    return result.returncode, (match.group(1).decode() if match else None), text


def expect_error(source, code=None, contains=None):
    status, found, text = check_source(source)
    if status <= 0 or not found:
        raise AssertionError(f"expected diagnostic for {source!r}, status {status}: {text}")
    if code is not None and found != code:
        raise AssertionError(f"expected {code}, got {found}: {text}")
    if contains is not None and contains not in text:
        raise AssertionError(f"expected message containing {contains!r}: {text}")
    return found, text


def expect_build_error(scratch, name, options=(), env=None):
    result = scratch.build(name, options, env, expect_success=False)
    if result.returncode != 1:
        raise AssertionError(f"expected failed build: {name}, status {result.returncode}")
    text = diagnostics(result)
    if "error[E" not in text:
        raise AssertionError(f"missing error[E...] diagnostic: {text}")
    return text


def assert_x86_64_elf(executable):
    data = Path(executable).read_bytes()
    if not data.startswith(b"\x7fELF\x02\x01\x01"):
        raise AssertionError(f"{executable}: not an x86-64 ELF64 executable")
    machine = int.from_bytes(data[18:20], "little")
    if machine != 62:
        raise AssertionError(f"{executable}: e_machine {machine}, expected 62")


def inspect_stack_segment(executable):
    try:
        result = subprocess.run(
            ["readelf", "--wide", "--program-headers", str(executable)],
            env=base_env(),
            capture_output=True,
        )
    except FileNotFoundError:
        return
    if result.returncode != 0:
        raise AssertionError(f"readelf failed: {result.stdout!r} {result.stderr!r}")
    stack = None
    for line in result.stdout.decode(errors="replace").splitlines():
        if line.lstrip().startswith("GNU_STACK "):
            stack = line
            break
    if stack is None:
        raise AssertionError("missing GNU_STACK program header")
    flags = stack.split()[6]
    if "E" in flags:
        raise AssertionError(f"executable stack: {stack}")


class Suite:
    def __init__(self):
        self.tests = []

    def test(self, fn):
        self.tests.append(fn)
        return fn

    def main(self, argv):
        require_compiler()
        filters = argv[1:]
        passed = 0
        failed = 0
        skipped = 0
        try:
            for fn in self.tests:
                name = fn.__name__
                if filters and not any(f in name for f in filters):
                    continue
                try:
                    fn()
                except Skip as skip:
                    skipped += 1
                    print(f"skip {name}: {skip}")
                except Exception as error:
                    failed += 1
                    print(f"FAIL {name}: {error}")
                else:
                    passed += 1
                    print(f"ok   {name}")
        finally:
            cleanup_all()
        print(f"native tests: {passed} passed, {failed} failed, {skipped} skipped")
        return 1 if failed or not (passed or skipped) else 0
