"""Native backend, ABI, binary I/O and cross-target integration tests."""

import os
import re
import subprocess
from pathlib import Path

from harness import (
    COMPILER,
    ROOT,
    Skip,
    Scratch,
    Suite,
    assert_run,
    assert_x86_64_elf,
    base_env,
    inspect_stack_segment,
    diagnostics,
    expect_build_error,
)

suite = Suite()
test = suite.test

MIXED = r"""
fn mixed(a: i8, x: f32, b: u8, y: f64, c: i16, d: u16, e: i32, f: u32,
         g: i64, z: f32, w: f64, p: f32, q: f64, r: f32, s: f64, t: f32, h: u64) {
    print("{a}|{x}|{b}|{y}|{c}|{d}|{e}|{f}|{g}|{z}|{w}|{p}|{q}|{r}|{s}|{t}|{h}")
}

fn float_first(a: f32, b: f64, c: f32, d: f64, e: f32, f: f64, g: f32, h: f64,
               i: f64, marker: i32): f64 {
    print("{a}|{b}|{c}|{d}|{e}|{f}|{g}|{h}|{i}|{marker}")
    return i
}

fn main(): i32 {
    mixed(-128, 1.25, 255, -2.5, -32768, 65535, -2147483648, 4294967295,
          -9223372036854775808, 3.75, 4.5, -5.125, 6.25, 7.5, 8.75, 9.125,
          18446744073709551615)
    print(float_first(-0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, -8.5, 31337))
    return 23
}
"""

MIXED_OUTPUT = (
    b"-128|1.25|255|-2.5|-32768|65535|-2147483648|4294967295|"
    b"-9223372036854775808|3.75|4.5|-5.125|6.25|7.5|8.75|9.125|"
    b"18446744073709551615\n"
    b"-0.5|1.5|2.5|3.5|4.5|5.5|6.5|7.5|-8.5|31337\n"
    b"-8.5\n"
)

VALUES = '''
fn text_tail(a: i32, b: i32, c: i32, d: i32, e: i32, left: text, right: text,
             take_left: bool): text {
    print("{a}|{b}|{c}|{d}|{e}")
    return if take_left { left } else { right }
}

fn optional_text(a: i32, b: i32, c: i32, d: i32, e: i32, value: text?, tag: i32): text? {
    print("{a}|{b}|{c}|{d}|{e}|{tag}")
    return value
}

fn optional_int(a: i32, b: i32, c: i32, d: i32, e: i32, value: u64?, tag: i32): u64? {
    print("{a}|{b}|{c}|{d}|{e}|{tag}")
    return value
}

fn show_text(value: text?) {
    let payload = value else {
        print("missing text")
        return
    }
    print("[{payload}]")
}

fn show_int(value: u64?) {
    let payload = value else {
        print("missing number")
        return
    }
    print(payload)
}

fn factorial(n: u8[0..8]): u64 {
    if n == 0 { return 1 }
    let child = factorial(n - 1)
    let total = checked_mul(child, u64(n)) else { return 0 }
    return total
}

fn plus32(x: f32, y: f32): f32 { return x + y }
fn plus64(x: f64, y: f64): f64 { return x + y }

fn limits(lo: i64, hi: u64) {
    print(lo >> 63)
    print(hi >> 63)
    print(lo / 3)
    print(hi % 10)
}

fn main() {
    print(text_tail(1, 2, 3, 4, 5, "λ\\0first", "second", true))
    print(text_tail(6, 7, 8, 9, 10, "λ\\0first", "second", false))
    show_text(optional_text(11, 12, 13, 14, 15, some("λ\\0payload"), 16))
    show_text(optional_text(17, 18, 19, 20, 21, some(""), 22))
    show_text(optional_text(23, 24, 25, 26, 27, none, 28))
    show_int(optional_int(29, 30, 31, 32, 33, some(18446744073709551615), 34))
    show_int(optional_int(35, 36, 37, 38, 39, some(0), 40))
    show_int(optional_int(41, 42, 43, 44, 45, none, 46))
    print(factorial(0))
    print(factorial(8))
    let x: f32 = 16777216.0
    let y: f64 = 16777216.0
    print(plus32(x, 1.0) == x)
    print(plus64(y, 1.0) > y)
    limits(-9223372036854775808, 18446744073709551615)
}
'''

VALUES_OUTPUT = (
    "1|2|3|4|5\nλ\0first\n"
    "6|7|8|9|10\nsecond\n"
    "11|12|13|14|15|16\n[λ\0payload]\n"
    "17|18|19|20|21|22\n[]\n"
    "23|24|25|26|27|28\nmissing text\n"
    "29|30|31|32|33|34\n18446744073709551615\n"
    "35|36|37|38|39|40\n0\n"
    "41|42|43|44|45|46\nmissing number\n"
    "1\n40320\ntrue\ntrue\n-1\n1\n-3074457345618258602\n5\n"
).encode()


@test
def default_backend_runs_mixed_and_exhausted_argument_banks():
    scratch = Scratch(MIXED)
    debug = scratch.build_binary("default-debug")
    assert_x86_64_elf(debug)
    inspect_stack_segment(debug)
    assert_run(debug, 23, MIXED_OUTPUT)

    release = scratch.build_binary("default-release", ["--release"])
    assert_run(release, 23, MIXED_OUTPUT)


@test
def native_backend_preserves_compound_values_recursion_and_scalar_widths():
    scratch = Scratch(VALUES)
    for name, profile in [("native-debug", "debug"), ("native-release", "release")]:
        exe = scratch.build_binary(
            name, ["--backend", "native", "--profile", profile]
        )
        assert_run(exe, 0, VALUES_OUTPUT)


@test
def cpu_levels_build_independently_of_host_support():
    scratch = Scratch(VALUES)
    baseline = None
    for cpu in [
        "generic",
        "native",
        "x86-64-v1",
        "x86-64-v2",
        "x86-64-v3",
        "x86-64-v4",
        "znver3",
    ]:
        exe = scratch.build_binary(cpu, ["--backend", "native", "--cpu", cpu])
        assert_x86_64_elf(exe)
        data = Path(exe).read_bytes()
        if baseline is None:
            baseline = data
        if cpu in ("generic", "x86-64-v1", "x86-64-v2"):
            if data != baseline:
                raise AssertionError(f"{cpu} differs from generic baseline")
        elif cpu in ("x86-64-v3", "x86-64-v4", "znver3"):
            if data == baseline:
                raise AssertionError(f"{cpu} matches generic baseline")
        else:
            assert_run(exe, 0, VALUES_OUTPUT)
    assert_run(scratch.path / "x86-64-v1", 0, VALUES_OUTPUT)

    result = scratch.build("v4", ["--backend", "native", "--cpu", "not-a-cpu"], expect_success=False)
    if result.returncode == 0:
        raise AssertionError("unknown CPU accepted")
    error = diagnostics(result)
    if "unsupported CPU" not in error or "not-a-cpu" not in error:
        raise AssertionError(f"unexpected CPU diagnostic: {error}")
    if (scratch.path / "v4").exists():
        raise AssertionError("failed build produced output")


@test
def simd_shift_and_andn_ceiling_and_equivalence():
    scratch = Scratch(
        r"""
        fn products(a: i32[-100..100], b: i32[-100..100], c: i64[-100..100], d: i64[-100..100]) {
            let p = a * b
            let q = b * b
            let r = c * d
            let s = d * d
            print("{p}|{q}|{r}|{s}")
        }
        fn bits(a: i64, b: i64, shift: i64[0..63], u: u64, count: u64[0..63]) {
            print((~a) & b)
            print(a >> shift)
            print(u >> count)
        }
        fn main() {
            products(-7, 4, -9, 3)
            bits(-8, 63, 2, 1152921504606846976, 10)
        }
    """
    )
    baseline = scratch.build_binary("baseline")
    v2 = scratch.build_binary("v2", ["--cpu", "x86-64-v2", "--simd"])
    v4 = scratch.build_binary("v4", ["--cpu", "x86-64-v4", "--simd"])
    native = scratch.build_binary("native", ["--cpu", "native"])

    def has(path, needle):
        return needle in Path(path).read_bytes()

    sse = bytes([0x66, 0x0F, 0x38, 0x40, 0xC1])
    evex = bytes([0x62, 0xF2, 0xFD, 0x08, 0x40, 0xC1])
    if has(baseline, sse):
        raise AssertionError("baseline contains SSE instruction")
    if not has(v2, sse) or has(v2, evex):
        raise AssertionError("x86-64-v2 SIMD encoding mismatch")
    if not has(v4, sse) or not has(v4, evex):
        raise AssertionError("x86-64-v4 SIMD encoding mismatch")
    expected = b"-28|16|-27|9\n7\n-2\n1125899906842624\n"
    assert_run(baseline, 0, expected)
    assert_run(native, 0, expected)
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.is_file() and b"sse4_1" in cpuinfo.read_bytes():
        assert_run(v2, 0, expected)
    result = scratch.build("scalar", ["--cpu", "generic", "--simd", "--explain-opt"])
    report = diagnostics(result)
    if "--simd (selection): 0 transformations" not in report or "CPU lacks SSE4.1" not in report:
        raise AssertionError(f"unexpected SIMD fallback: {report}")
    scalar = scratch.path / "scalar"
    if has(scalar, sse) or has(scalar, evex):
        raise AssertionError("generic SIMD fallback exceeded the CPU ceiling")
    assert_run(scalar, 0, expected)


@test
def tail_recursion_and_forwarded_return_are_independent():
    scratch = Scratch(
        r"""
        fn descend(n: u64[0..1000000], a: u16, b: u16): u16 {
            if n == 0 { return a }
            return descend(n - 1, b, a)
        }
        fn inner(t: text): text? { return some(t) }
        fn outer(t: text): text? { return inner(t) }
        fn show(t: text?) {
            let x = t else { return }
            print(x)
        }
        fn main() {
            print(descend(999999, 19, 23))
            show(outer("λ\0destination"))
        }
    """
    )
    result = scratch.build(
        "optimized",
        ["--tail-call", "--memory-opt", "--explain-opt"],
    )
    report = diagnostics(result)
    if "--tail-call (selection): 1 transformations" not in report:
        raise AssertionError(f"missing tail-call report: {report}")
    if "--memory-opt (selection):" not in report:
        raise AssertionError(f"missing memory-opt report: {report}")
    if "--const-fold" in report:
        raise AssertionError(f"unexpected const-fold report: {report}")
    assert_run(
        scratch.path / "optimized",
        0,
        "23\nλ\0destination\n".encode(),
    )


def _write_file_io_source(scratch, target):
    path = scratch.path / "data.bin"
    shown = f"Z:{path}" if "windows" in target else str(path)
    source = FILE_IO.replace("PATH_PLACEHOLDER", shown).replace(
        "MISSING_PLACEHOLDER", f"{shown}.missing"
    )
    return source, path


def _cross_run(target, linker, runner, source, code, expected, stdin=b""):
    scratch = Scratch(source)
    win = "windows" in target
    narrow = target.startswith("i686")
    name = "test.exe" if win else "test"
    options = ["--target", target, "--memory-opt", "--tail-call", "--fast-div"]
    if target.startswith("aarch64"):
        options.append("--simd")
    scratch.build(name, options, env={"TICK_LINKER": linker, "TICK_WIN64_LINKER": linker})
    path = scratch.path / name
    data = path.read_bytes()
    if win:
        pe = int.from_bytes(data[60:64], "little")
        machine = b"PE\0\0\x4c\x01" if narrow else b"PE\0\0\x64\x86"
        if data[pe : pe + 6] != machine:
            raise AssertionError(f"unexpected PE header for {target}")
        if data[pe + 24 : pe + 26] != bytes([11, 1 if narrow else 2]):
            raise AssertionError(f"unexpected PE optional header magic for {target}")
        if data[pe + 95] & 1 == 0:
            raise AssertionError(f"PE image for {target} lacks NX_COMPAT")
    else:
        expected_magic = b"\x7fELF\x01\x01\x01" if narrow else b"\x7fELF\x02\x01\x01"
        if data[:7] != expected_magic:
            raise AssertionError(f"unexpected ELF header for {target}")
        machine = [3, 0] if narrow else [183, 0]
        if list(data[18:20]) != machine:
            raise AssertionError(f"unexpected ELF machine for {target}")
        inspect_stack_segment(path)
    out = subprocess.run([runner, path], input=stdin, capture_output=True, env=base_env(), timeout=60)
    if out.returncode != code:
        raise AssertionError(f"cross run {target} exit {out.returncode}: {out!r}")
    if out.stdout != expected:
        raise AssertionError(
            f"cross run {target} stdout {out.stdout!r}, expected {expected!r}"
        )


def _verify_cross(target, env_prefix):
    linker = os.environ.get(f"{env_prefix}_LINKER")
    if not linker:
        raise Skip(f"set {env_prefix}_LINKER and {env_prefix}_RUNNER")
    runner = os.environ.get(f"{env_prefix}_RUNNER", "")
    if not runner:
        raise AssertionError(f"set {env_prefix}_RUNNER for cross execution")
    _cross_run(target, linker, runner, r"""
        fn mark(n: i32): i32 {
            print(n)
            return n
        }
        fn choose(a: i32, b: i32 = a, c: i32 = b): i32 { return c }
        fn word(ok: bool): text? {
            if ok { return some("yes") }
            return none
        }
        fn main() {
            let values = [3, 4]
            for item in values { print(item) }
            print(values[1])
            print(values.get(2) else choose(mark(7)))
            print(values.get(0) else mark(8))
            print(word(false) else "no")
            print(word(true) else "no")
        }
    """, 0, b"3\n4\n4\n7\n7\n3\nno\nyes\n")
    _cross_run(target, linker, runner, TEXT_BYTES, 0, TEXT_BYTES_OUTPUT)
    _cross_run(target, linker, runner, LARGE_FRAME, 0, b"42\n")
    _cross_run(target, linker, runner, r"""
        struct Wide { label: text
            x: i32
            y: i32 }
        fn mark(x: i32): i32 {
            print(x)
            return x
        }
        fn show(a: i32, wide: Wide, b: i32, c: i32, d: i32, e: i32, f: i32) {
            print(a)
            print(wide.label)
            print(wide.x)
            print(wide.y)
            print(b)
            print(c)
            print(d)
            print(e)
            print(f)
        }
        fn main() {
            show(f: mark(7), wide: Wide(y: mark(3), label: "label", x: mark(2)),
                a: mark(1), e: mark(6), c: mark(4), b: mark(9), d: mark(5))
        }
    """, 0, b"7\n3\n2\n1\n6\n4\n9\n5\n1\nlabel\n2\n3\n9\n4\n5\n6\n7\n")
    _cross_run(target, linker, runner, r"""
        fn mark(value: i32): i32 {
            print(value)
            return value
        }
        fn step(n: i32[1..10]): i32[0..9] {
            print(n)
            return n - 1
        }
        fn repeat(n: i32[0..10], value: i32): i32 {
            if n == 0 { return value }
            return repeat(value: mark(value), n: step(n))
        }
        fn main() { print(repeat(3, 7)) }
    """, 0, b"7\n3\n7\n2\n7\n1\n7\n")


    _cross_run(
        target, linker, runner, BYTE_BUFFERS, 0, BYTE_BUFFERS_OUTPUT, BYTE_BUFFERS_INPUT
    )
    file_source, file_path = _write_file_io_source(Scratch(), target)
    _cross_run(target, linker, runner, file_source, 0, b"ABC")
    if file_path.read_bytes() != b"ABCBC":
        raise AssertionError(f"file content mismatch on {target}")
    if target.startswith("i686"):
        _cross_run(target, linker, runner, NARROW, 37, NARROW_OUTPUT)
    else:
        for source, code, expected in [
            (MIXED, 23, MIXED_OUTPUT),
            (VALUES, 0, VALUES_OUTPUT),
        ]:
            _cross_run(target, linker, runner, source, code, expected)
    if target.startswith("aarch64"):
        _cross_run(
            target,
            linker,
            runner,
            r"""
            fn pair(a: i32[-100..100], b: i32[-100..100], c: i32[-100..100]): i32 {
                let x = a * b
                let y = b * c
                return x - y
            }
            fn main() { print(pair(9, -2, -7)) }
        """,
            0,
            b"-32\n",
        )
    source = "fn main() {\n"
    for i in range(1100):
        source += f"let item{i} = {i}\n"
    source += "print(item1099)\n}\n"
    _cross_run(target, linker, runner, source, 0, b"1099\n")


@test
def cross_link_and_run_aarch64_when_configured():
    _verify_cross("aarch64-linux-gnu", "TICK_TEST_AARCH64")


@test
def cross_link_and_run_win64_when_configured():
    _verify_cross("x86_64-pc-windows-gnu", "TICK_TEST_WIN64")


@test
def cross_link_and_run_i686_when_configured():
    _verify_cross("i686-linux-gnu", "TICK_TEST_I686")


@test
def cross_link_and_run_win32_when_configured():
    _verify_cross("i686-pc-windows-gnu", "TICK_TEST_WIN32")


LARGE_FRAME = '''
fn end(values: i32[4097]): i32 {
    let value = array_get(values, 4096) else { return 0 }
    return value
}
fn main(): i32 {
    let mut bytes = zero_bytes(32760)
    let numbers: i32[4097] = array_fill(42, 4097)
    let before = buffer_byte(bytes, 32759) else { return 1 }
    if before != 0  or  not buffer_set(bytes, 32759, 7) { return 2 }
    let after = buffer_byte(bytes, 32759) else { return 3 }
    if after != 7 { return 4 }
    print(end(numbers))
    return 0
}
'''


@test
def fixed_array_frame_budget():
    for options in [[], ["--release"]]:
        assert_run(Scratch(LARGE_FRAME).build_binary("large-frame", options), 0, b"42\n")

    project = Scratch("""fn main() {
        let first = zero_bytes(65536)
        let second = zero_bytes(8192)
        print(buffer_len(first))
        print(buffer_len(second))
    }""")

    def configure(limit):
        project.write("project.tkc", 'project: {name: "frame", entry: "main.tk"}\n'
                      f"limits: {{frame-bytes: {limit}}}\n")

    configure(73728)
    result = project.run_tick(["run", "--release"])
    assert result.returncode == 0 and b"65536\n8192\n" in result.stdout, diagnostics(result)[:500]
    configure(73727)
    for options in [[], ["--release"]]:
        result = project.run_tick(["build", *options, "-o", "rejected"])
        text = diagnostics(result)
        assert result.returncode == 1 and "error[E223]" in text, text[:500]
        assert "limits.frame-bytes permits 73727, observed at least 73728" in text, text[:500]
        assert not (project.path / "rejected").exists()


TEXT_BYTES = '''
fn source(): text {
    print("source")
    return "é\\0"
}
fn index(): usize {
    print("index")
    return 1
}
fn show(byte: u8?) {
    let value = byte else {
        print("none")
        return
    }
    print(value)
}
fn lookup(input: text, i: usize): u8? { return text_byte(input, i) }
fn main() {
    print(text_len("é\\0") | 0)
    show(text_byte(source(), index()))
    show(lookup("é\\0", 0))
    show(lookup("é\\0", 2))
    show(lookup("é\\0", 3))
    show(lookup("", 0))
    let mut biggest: usize = 0
    biggest = ~biggest
    show(lookup("é\\0", biggest))
    let unused = text_byte(source(), index())
}
'''
TEXT_BYTES_OUTPUT = b"3\nsource\nindex\n169\n195\n0\nnone\nnone\nnone\nsource\nindex\n"

FILE_IO = '''
fn copy_text(mut dst: u8[160], source: text): usize {
    let len: usize = text_len(source)
    for i in 0..len {
        let b = text_byte(source, i) else { return i }
        if not buffer_set(dst, i, b) { return i }
    }
    if not buffer_set(dst, len, 0) { return len }
    return len
}
fn open_absent(path: u8[160]): bool {
    let fd = file_open(path, false) else { return true }
    if not file_close(fd) { return false }
    return false
}
fn write_tail(fd: usize, data: u8[3], start: usize, count: usize): usize? {
    return file_write(fd, data, start, count)
}
fn read_tail(fd: usize, mut data: u8[4]): usize? {
    return file_read(fd, data, 1, 3)
}
fn rejects_write(fd: usize, data: u8[3], start: usize, count: usize): bool {
    let wrote = file_write(fd, data, start, count) else { return true }
    return false
}
fn main(): i32 {
    let mut path = zero_bytes(160)
    let length = copy_text(path, "PATH_PLACEHOLDER")
    let create = true
    let fd = file_open(path, create) else { return 1 }
    let mut out = zero_bytes(3)
    if not buffer_set(out, 0, 65) { return 2 }
    if not buffer_set(out, 1, 66) { return 3 }
    if not buffer_set(out, 2, 67) { return 4 }
    let written = file_write(fd, out) else { return 5 }
    if written != 3 { return 6 }
    let mut huge: usize = 0
    huge = ~huge
    if not rejects_write(fd, out, huge, 2) { return 19 }
    if not rejects_write(fd, out, 1, huge) { return 20 }
    if not rejects_write(fd, out, 4, 0) { return 21 }
    if not rejects_write(fd, out, 2, 2) { return 22 }
    let empty = write_tail(fd, out, 3, 0) else { return 23 }
    if empty != 0 { return 24 }
    let tail = write_tail(fd, out, 1, 2) else { return 25 }
    if tail != 2 { return 26 }
    if not file_close(fd) { return 7 }
    let reader = file_open(path, false) else { return 8 }
    let mut back = zero_bytes(3)
    let got = file_read(reader, back) else { return 9 }
    if got != 3 { return 10 }
    let mut partial = zero_bytes(4)
    if not buffer_set(partial, 0, 111)  or  not buffer_set(partial, 3, 112) { return 27 }
    let short = read_tail(reader, partial) else { return 28 }
    if short != 2 { return 29 }
    let first = buffer_byte(partial, 0) else { return 30 }
    let second = buffer_byte(partial, 1) else { return 31 }
    let third = buffer_byte(partial, 2) else { return 32 }
    let fourth = buffer_byte(partial, 3) else { return 33 }
    if first != 111  or  second != 66  or  third != 67  or  fourth != 112 { return 34 }
    let eof: usize[0..1] = file_read(reader, back, 1, 1) else { return 11 }
    if eof != 0 { return 12 }
    if not file_close(reader) { return 13 }
    if not write_bytes(back) { return 14 }
    let mut unterminated = zero_bytes(160)
    let copied = copy_text(unterminated, "PATH_PLACEHOLDER")
    if copied == 0  or  not buffer_set(unterminated, 159, 65) { return 15 }
    if not open_absent(unterminated) { return 16 }
    let mut missing = zero_bytes(160)
    let missing_len = copy_text(missing, "MISSING_PLACEHOLDER")
    if missing_len == 0  or  not open_absent(missing) { return 17 }
    if length == 0 { return 18 }
    return 0
}
'''


@test
def beta4_checked_text_and_lexer_fragment():
    scratch = Scratch(TEXT_BYTES)
    for profile in ["debug", "release"]:
        exe = scratch.build_binary(profile, ["--profile", profile])
        assert_run(exe, 0, TEXT_BYTES_OUTPUT)

    probe = (ROOT / "bootstrap" / "lexer_probe.tk").read_text().replace(
        "fn main() {",
        'fn text_len(): i32 { return 42 }\nfn main() {\n    print(text_len())',
    )
    scratch = Scratch(probe)
    scratch.write(
        "numeric_digits.tk", (ROOT / "bootstrap" / "numeric_digits.tk").read_text()
    )
    exe = scratch.build_binary("probe", ["--release"])
    assert_run(exe, 0, b"42\n6\n5\n2\n-\n-\n-\n1\n")


@test
def checked_file_io():
    source, path = _write_file_io_source(Scratch(), "native")
    scratch = Scratch(source)
    for profile in ["debug", "release"]:
        exe = scratch.build_binary(profile, ["--profile", profile])
        assert_run(exe, 0, b"ABC")
        if Path(path).read_bytes() != b"ABCBC":
            raise AssertionError("file content mismatch")
    for source in [
        "fn main() { let b = zero_bytes(8)\n let fd = file_open(b, false) else { return }\n let n = file_read(fd, b) }",
        "fn main() { let b = zero_bytes(8)\n let fd = file_open(1, true) }",
        "fn main() { let b = zero_bytes(8)\n let n = file_write(1, 7) }",
        "fn main() { let b = zero_bytes(8)\n let n = file_write(1, b, 1) }",
        "fn main() { let mut b = zero_bytes(8)\n let n = file_read(1, b, true, 1) }",
        'fn main() { let ok = file_close("x") }',
        "fn main() { let b = zero_bytes(8)\n let fd = file_open(b, 1) }",
    ]:
        expect_build_error(Scratch(source), "invalid")


@test
def bootstrap_binary_stream():
    scratch = Scratch(
        '''use project.binary_stream
fn main(): i32 {
    let mut path = zero_bytes(2)
    if not buffer_set(path, 0, 105) { return 1 }
    let input = file_open(path, false) else { return 2 }
    if not buffer_set(path, 0, 111) { return 3 }
    let output = file_open(path, true) else { return 4 }
    let copied = binary_stream.copy(input, output)
    let closed_input = file_close(input)
    let closed_output = file_close(output)
    return if copied  and  closed_input  and  closed_output { 0 } else { 5 }
}
'''
    )
    scratch.write(
        "binary_stream.tk", (ROOT / "bootstrap" / "binary_stream.tk").read_text()
    )
    exe = scratch.build_binary("copy", ["--release"])
    for data in [b"", (bytes(range(256)) * 33)[:8193]]:
        scratch.write("i", data)
        out = subprocess.run([str(exe)], cwd=scratch.path, env=base_env(), capture_output=True)
        if out.returncode != 0:
            raise AssertionError(f"binary_stream exited {out.returncode}: {out.stderr!r}")
        copied = (scratch.path / "o").read_bytes()
        if copied != data:
            raise AssertionError("binary_stream copy mismatch")


BYTE_BUFFERS = '''
fn index(): usize {
    print("index")
    return 1
}
fn byte(): u8 {
    print("byte")
    return 255
}
fn fill(mut out: u8[3], value: u8) {
    if not buffer_set(out, 2, value) { print("fill failed") }
}
fn peek(bytes: u8[3]): u8 {
    let value = buffer_byte(bytes, 2) else { return 0 }
    return value
}
fn main(): i32 {
    let sentinel = 42
    let mut data = zero_bytes(3)
    let unused = buffer_set(data, index(), byte())
    let mut outside: usize = 0
    outside = ~outside
    if buffer_set(data, outside, byte()) { return 1 }
    if buffer_set(data, buffer_len(data), 9) { return 2 }
    let observed = buffer_byte(data, 1) else { return 3 }
    print(observed)
    print(sentinel)
    fill(data, 77)
    print(peek(data))
    let miss = buffer_byte(data, outside) else {
        for iteration in 0..2 {
            let mut page = zero_bytes(7)
            let zero = buffer_byte(page, 6) else { return 4 }
            if zero != 0 { return 5 }
            if not buffer_set(page, 6, 99) { return 6 }
        }
        if not write_bytes(data) { return 7 }
        let mut input = zero_bytes(4)
        let len: usize[0..4] = read_bytes(input) else { return 9 }
        if len != 3 { return 10 }
        let eof = read_bytes(input) else { return 11 }
        if eof != 0 { return 12 }
        if not write_bytes(input) { return 13 }
        return 0
    }
    return 8
}
'''
BYTE_BUFFERS_INPUT = b"\xff\r\n"
BYTE_BUFFERS_OUTPUT = b"index\nbyte\nbyte\n255\n42\n77\n\0\xffM\xff\r\n\0"


@test
def checked_byte_buffers():
    scratch = Scratch(BYTE_BUFFERS)
    for profile in ["debug", "release"]:
        exe = scratch.build_binary(profile, ["--profile", profile])
        assert_run(exe, 0, BYTE_BUFFERS_OUTPUT, BYTE_BUFFERS_INPUT)
    for source in [
        "fn main() { let b = zero_bytes(0) }",
        "fn main() { let b = zero_bytes(65537) }",
        "fn main() { let p = zero_bytes(4097)\nlet fd = file_open(p, false) }",
        "fn main() { let a = zero_bytes(65536)\n let b = zero_bytes(1) }",
        "fn main() { let b = zero_bytes(8)\n buffer_set(b, 0, 2) }",
        "fn main() { let b = zero_bytes(8)\n let n = read_bytes(b) }",
        "fn main() { let b = zero_bytes(8)\n let a = b }",
        "fn main() { let mut b = zero_bytes(8)\n b = zero_bytes(8) }",
        'fn main() { let b = zero_bytes(8)\n print("{b}") }',
        "fn f(a: usize) {}\nfn main() { let b = zero_bytes(8)\n f(b) }",
        "fn f(a: u8[8]) {}\nfn main() { let b = zero_bytes(7)\n f(b) }",
        "fn f(mut a: u8[8], b: u8[8]) {}\nfn main() { let mut x = zero_bytes(8)\n f(x, x) }",
        "fn f(mut a: u8[8]) {}\nfn main() { let x = zero_bytes(8)\n f(x) }",
        "fn f(mut a: u8[8]) {}\nfn main() { let mut x = zero_bytes(8)\n let len = buffer_len(a) }",
        "fn f(mut a: u8[8]) {}\nfn main() { let mut x = zero_bytes(8)\n f(mut x) }",
        "fn f(a: mut usize) {}\nfn main() { }",
    ]:
        expect_build_error(Scratch(source), "invalid")


@test
def tick_object_headers_match_native_writers():
    scratch = Scratch()
    for module in ["elf32_header", "elf64_header", "coff_header"]:
        scratch.write(
            f"{module}.tk", (ROOT / "bootstrap" / f"{module}.tk").read_text()
        )
    for target, arm, narrow in [
        ("x86_64-linux-gnu", False, False),
        ("aarch64-linux-gnu", True, False),
        ("i686-linux-gnu", False, True),
        ("x86_64-pc-windows-gnu", False, False),
        ("i686-pc-windows-gnu", False, True),
    ]:
        scratch.write(
            "main.tk",
            FILE_IO.replace("PATH_PLACEHOLDER", "fixture.bin").replace(
                "MISSING_PLACEHOLDER", "fixture.bin.missing"
            ),
        )
        fixture = f"{target}.o"
        result = scratch.run_tick(["emit-object", "main.tk", fixture, "--target", target])
        if result.returncode != 0:
            raise AssertionError(
                f"object emission for {target} failed: {diagnostics(result)}"
            )
        obj = (scratch.path / fixture).read_bytes()
        if "windows" in target:
            table = int.from_bytes(obj[8:12], "little")
            count = int.from_bytes(obj[12:16], "little")
            module = "coff_header"
            args = f"{'true' if narrow else 'false'}, {table}, {count}"
            length = 20
        elif narrow:
            shoff = int.from_bytes(obj[32:36], "little")
            module = "elf32_header"
            args = f"{shoff}"
            length = 52
        else:
            shoff = int.from_bytes(obj[40:48], "little")
            module = "elf64_header"
            args = f"{'true' if arm else 'false'}, {shoff}"
            length = 64
        scratch.write(
            "main.tk",
            f"use project.{module}\nfn main(): i32 {{ return if {module}.write({args}) {{ 0 }} else {{ 1 }} }}\n",
        )
        exe = scratch.build_binary(f"emit-{target}", ["--release"])
        assert_run(exe, 0, obj[:length])


@test
def i686_reports_unsupported_widths_without_invoking_linker():
    for source in [
        "let x: f64 = 0.0",
        "let x: u64 = 1",
        "let x: i64? = none",
        "fn bad(x: u64[]) {}",
        'fn bad(): f64 { return 1.0 }',
    ]:
        for target in ["i686-linux-gnu", "i686-pc-windows-gnu"]:
            scratch = Scratch(source)
            linker = scratch.write("unexpected-link", "#!/bin/sh\ntouch invoked\nexit 1\n")
            linker.chmod(0o700)
            text = expect_build_error(
                scratch, "bad", ["--target", target, "--dce"], {"TICK_LINKER": str(linker)}
            )
            if "error[E_TARGET_TYPE]" not in text or (scratch.path / "invoked").exists():
                raise AssertionError(f"expected target type error before linking: {text}")


@test
def manifest_sccp_fast_div_and_negative_diagnostics():
    scratch = Scratch(
        r"""
        fn demo(flag: bool, x: u64) {
            let mut n = 0
            if flag { n = 5 } else { n = 5 }
            print(n)
            for i in 0..4 { print(i) }
            print(x / 10)
            print(x % 10)
        }
        fn main() { demo(false, 18446744073709551615) }
    """
    )
    scratch.write(
        "project.tkc",
        r"""
        project: { name: "passes", entry: "main.tk" }
        optimizations: { sccp: true, "fast-div": true, "explain-opt": true }
    """,
    )
    result = scratch.run_tick(["build", "-o", "optimized"])
    if result.returncode != 0:
        raise AssertionError(f"manifest build failed: {diagnostics(result)}")
    report = diagnostics(result)
    if not re.search(r"--sccp \(IR\): [1-9]", report):
        raise AssertionError(f"unexpected sccp report: {report}")
    if "--fast-div (selection): 2 transformations" not in report:
        raise AssertionError(f"unexpected fast-div report: {report}")
    if "--dce" in report:
        raise AssertionError(f"unexpected dce report: {report}")
    assert_run(
        scratch.path / "optimized",
        0,
        b"5\n0\n1\n2\n3\n1844674407370955161\n5\n",
    )
    conflict = scratch.build(
        "reference", ["--fast-div", "--backend", "cranelift"], expect_success=False
    )
    if conflict.returncode != 2 or (scratch.path / "reference").exists():
        raise AssertionError(f"unexpected backend result: {diagnostics(conflict)}")


@test
def rejects_unavailable_backend():
    scratch = Scratch(MIXED)
    result = scratch.build("reference", ["--backend", "cranelift"], expect_success=False)
    if result.returncode != 2 or "--backend native" not in diagnostics(result):
        raise AssertionError(f"expected native backend usage: {diagnostics(result)}")
    if (scratch.path / "reference").exists():
        raise AssertionError("failed build produced output")


@test
def native_x86_encoding_fields():
    scratch = Scratch((ROOT / "bootstrap" / "x86_probe.tk").read_text())
    scratch.write(
        "x86_fields.tk", (ROOT / "bootstrap" / "x86_fields.tk").read_text()
    )
    exe = scratch.build_binary("probe", ["--release"])
    expected = []
    for reg in range(16):
        for rm in range(16):
            ext = (reg // 8) * 4 + rm // 8
            expected.append("-" if ext == 0 else str(64 + ext))
            expected.append(f"{64 + ext}\n{72 + ext}\n{72 + ext}")
            for mode in range(4):
                expected.append(str(mode * 64 + (reg % 8) * 8 + rm % 8))
        expected.append("36" if reg % 8 == 4 else "-")
        expected.append(f"2\n1\n{1 if reg % 8 == 5 else 0}\n1\n2")
    assert_run(exe, 0, ("\n".join(expected) + "\n").encode())


NUMERICS = '''
fn marker(): bool {
    print("called")
    return true
}
fn small(a: i8, b: i8) {
    let skip = checked_mul(a, b) else {
        print("small overflow")
        return
    }
    print(skip)
}
fn divide(a: i64, b: i64) {
    let result = checked_rem(a, b) else {
        print("bad divisor")
        return
    }
    print(result)
}
fn add(a: u64, b: u64) {
    let result = checked_add(a, b) else {
        print("wide overflow")
        return
    }
    print(result)
}
fn bits(a: u8[1..7], b: u8[0..8]): u8[1..15] { return a | b }
fn scaled(a: i32[-16..16]): i32 { return (a * 8) + 0 }
fn deep(x: u8[0..1]): u8 { return x + (x + (x + (x + (x + x)))) }
fn keep(): i32 {
    print("kept")
    return 1
}
fn unreachable_function() {
    print("unique uncalled payload :: 22c1e2")
}
fn main() {
    let a: f32 = 0.0
    let b: f64 = 0.0
    let x = a / a
    let y = b / b
    let eq32 = x == x
    let ne32 = x != x
    let lt32 = x < a
    let le32 = x <= a
    let gt32 = x > a
    let ge32 = x >= a
    print("{eq32}{ne32}{lt32}{le32}{gt32}{ge32}")
    let eq64 = y == y
    let ne64 = y != y
    let lt64 = y < b
    let le64 = y <= b
    let gt64 = y > b
    let ge64 = y >= b
    print("{eq64}{ne64}{lt64}{le64}{gt64}{ge64}")
    let minus_a = -a
    let minus_b = -b
    print("{minus_a}{minus_b}")
    let skip_and = false  and  marker()
    let skip_or = true  or  marker()
    print("{skip_and}{skip_or}")
    print(true  and  marker())
    small(-128, -1)
    small(-42, 3)
    divide(-9223372036854775808, -1)
    divide(7, 0)
    divide(-13, 7)
    add(18446744073709551615, 1)
    add(18446744073709551614, 1)
    let k = bits(5, 8)
    let s = scaled(-9)
    let d = deep(1)
    let id = keep() * 1
    print("{k}{s}{d}{id}")
}
'''
NUMERICS_OUTPUT = (
    b"falsetruefalsefalsefalsefalse\n"
    b"falsetruefalsefalsefalsefalse\n"
    b"-0-0\nfalsetrue\ncalled\ntrue\nsmall overflow\n-126\nbad divisor\n"
    b"bad divisor\n-6\nwide overflow\n18446744073709551615\nkept\n13-7261\n"
)


@test
def checked_boundaries_nan_short_circuit_and_spilling():
    scratch = Scratch(NUMERICS)
    for profile in ["debug", "release"]:
        exe = scratch.build_binary(profile, ["--profile", profile])
        assert_run(exe, 0, NUMERICS_OUTPUT)
        marker = b"unique uncalled payload :: 22c1e2"
        present = marker in Path(exe).read_bytes()
        if present != (profile == "debug"):
            raise AssertionError(
                f"uncalled function retention mismatch in {profile}"
            )


NARROW = '''
fn rotate(n: u16[0..60000], a: u8, b: u8): u8 {
    if n == 0 { return a }
    return rotate(n - 1, b, a)
}
fn pass(v: text?, a: isize, b: usize, f: f32, g: f32): text? {
    print("{a}|{b}|{f}|{g}")
    return v
}
fn go(v: text?): text? { return pass(v, -2147483648, 4294967295, -0.0, 1.25) }
fn ratio(a: f32, b: f32): f32 { return a / b }
fn integers(x: usize, y: isize) {
    print(x / 10)
    print(x % 10)
    print(y / 3)
    let valid = checked_mul(x, 2)
    let absent = valid else {
        print("overflow")
        return
    }
    print(absent)
}
fn main(): i32 {
    integers(4294967295, -2147483648)
    let h = go(some("λ\\0i686")) else { return 1 }
    print(h)
    print(rotate(59999, 7, 19))
    let x: f32 = 0.0
    let y = ratio(x, x)
    print(y != y)
    return 37
}
'''
NARROW_OUTPUT = (
    b"429496729\n5\n-715827882\noverflow\n-2147483648|4294967295|-0|1.25\n"
    b"\xce\xbb\0i686\n19\ntrue\n"
)
