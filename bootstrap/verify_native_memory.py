"""Deterministic differential tests for the self-hosted AMD64 memory paths."""
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
TICK = Path(sys.argv[1]).resolve()
ALL = ("--release --sccp --tail-call --memory-opt --fast-div --simd "
       "--copy-prop --bounds-opt --lto --whole-program").split()
WIN = ["--target", "x86_64-pc-windows-gnu"]


def run(*args, **kwargs):
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            timeout=60, **kwargs)
    if result.returncode:
        raise RuntimeError(args, result.returncode, result.stdout.decode(errors="replace"))
    return result.stdout


def generate(src, seed):
    rng = random.Random(seed)
    lines = ['''fn read(values: u8[], i: usize): i32 {
    let byte = array_get(values, i) else { return -1 }
    return i32(byte)
}
fn take(values: ref mut u8[]): i32 {
    let byte = array_pop(values) else { return -1 }
    return i32(byte)
}
fn change(values: ref mut u8[], i: usize, byte: u8): bool {
    return array_set(values, i, byte)
}''']
    expected = []
    values = []
    for batch in range(8):
        lines.append(f"fn step{batch}(a: ref mut u8[]) {{")
        fixed = [42] * 17
        lines.append("let mut b: u8[17] = array_fill(42, 17)")
        for i in range(96):
            op = rng.choice(["push", "push", "pop", "set", "get", "fixed", "size"])
            arr = fixed if op == "fixed" else values
            n = len(arr)
            index = rng.choice([0, max(0, n - 1), n, n + 1, 2**64 - 1, rng.randrange(50)])
            value = rng.randrange(256)
            if op == "push":
                expr, result = f"array_push(a, {value})", True
                arr.append(value)
            elif op == "pop":
                expr, result = "take(a)", arr.pop() if n else -1
            elif op in ("set", "fixed"):
                name = "change(a" if op == "set" else "buffer_set(b"
                expr, result = f"{name}, {index}, {value})", index < n
                if result:
                    arr[index] = value
            elif op == "get":
                expr, result = f"read(a, {index})", arr[index] if index < n else -1
            else:
                expr, result = "array_len(a)", n
            lines.append(f"print({expr})")
            expected.append(str(result).lower())
        for i, byte in enumerate(fixed):
            lines += [f"let x{i} = array_get(b, {i}) else {{ return }}", f"print(x{i})"]
            expected.append(str(byte))
        lines.append("}")
    lines += ["fn main() {", "let mut a: u8[] = array_new()"]
    lines.extend(f"step{i}(a)" for i in range(8))
    lines += ["for i in usize(0)..array_len(a) { print(read(a, i)) }", "}"]
    expected.extend(map(str, values))
    src.write_text("\n".join(lines) + "\n")
    return ("\n".join(expected) + "\n").encode()


def negative(root):
    cases = [
        ("E210", "fn f(a: u8[]) { array_push(a, 1) }"),
        ("E210", "fn f(a: u8[]) { let n = array_pop(a) }"),
        ("E210", "fn f(a: u8[4]) { let n = file_read(0, a) }"),
        ("E223", "fn f(a: ref mut u8[], b: u8[]) {}\nfn g(a: ref mut u8[]) { f(a, a) }"),
        ("E223", "fn f(a: u8[]) { let b = a }"),
        ("E223", "fn f(a: u8[3]) {}\nfn g() { let a = zero_bytes(4)\nf(a) }"),
        ("E223", "fn f() { let a: text[4097] = array_fill(\"a\", 4097) }"),
        ("E218", "fn f() { let mut a = zero_bytes(17)\nlet n = __tick_tcp_address(0, a) }"),
        ("E_FFI", 'export "C" fn realloc(n: usize): usize { return n }'),
        ("E305", "fn f(a: u8[], i: usize) { let n = array_get(a, i + 1) }"),
    ]
    win_cases = [
        ("E223", "fn f() { let mut a = zero_bytes(599)\nlet n = __tick_win_find_next(a) }"),
        ("E223", "fn f() { let mut a = zero_bytes(51)\nlet n = __tick_win_info(a) }"),
        ("E223", "fn f() { let a = zero_bytes(2048)\nlet n = __tick_win_move(a) }"),
    ]
    source = root / "invalid.tk"
    for flags, probes in [([], cases), (WIN, cases + win_cases)]:
        for code, body in probes:
            source.write_text(body + "\nfn main() {}\n")
            output = root / "unwanted"
            plain = ["emit-object", source, output, *flags] if flags else ["check", source]
            for cmd in [plain, ["build", source, *flags, *ALL, "-o", output]]:
                proc = subprocess.run([TICK, *cmd], capture_output=True, timeout=15)
                log = proc.stdout + proc.stderr
                if not proc.returncode or output.exists() or f"error[{code}]".encode() not in log:
                    raise AssertionError((body, cmd, log))


def allocations(root):
    wrapper = root / "link"
    wrapper.write_text('#!/bin/sh\nexec cc "$@" -Wl,--wrap=malloc,--wrap=free,--wrap=realloc\n')
    wrapper.chmod(0o700)
    obj = root / "guards.o"
    run("cc", "-Wall", "-Werror", "-c", HERE / "allocation_conformance.c", "-o", obj)
    env = dict(os.environ, TICK_LINUX64_LINKER=str(wrapper))
    for flags in [[], ALL]:
        exe = root / "alloc"
        run(TICK, "build", HERE / "allocation_conformance.tk", *flags, "--link", obj,
            "-o", exe, env=env)
        for i in range(27):
            run(exe, env=dict(os.environ, FAIL_AT=str(i)))
        exe.unlink()


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    negative(root)
    allocations(root)
    print("46 diagnostic checks and 54 guarded allocation runs passed", flush=True)
    targets = [([], [], os.environ.copy())]
    if os.getenv("WIN_CC"):
        targets.append((WIN, [os.getenv("WINE", "wine")],
                        dict(os.environ, TICK_LINKER=os.environ["WIN_CC"])))
    for target, runner, env in targets:
        for flags in [[], ["--bounds-opt"], ["--copy-prop"], ALL]:
            sources = [(HERE / "native_memory_conformance.tk", ["seven77"], b"")]
            if target:
                sources.append((HERE / "search_conformance.tk", [], b""))
            for seed in (239, 167):
                path = root / f"generated{seed}.tk"
                sources.append((path, [], generate(path, seed)))
            for src, args, expected in sources:
                exe = root / ("probe.exe" if target else "probe")
                run(TICK, "build", src, *target, *flags, "-o", exe, env=env)
                actual = run(*runner, exe, *args, cwd=root)
                if actual != expected:
                    raise AssertionError((src, target, flags, len(actual), len(expected)))
                exe.unlink()
        print("Win64" if target else "Linux", "native and randomized traces passed", flush=True)
