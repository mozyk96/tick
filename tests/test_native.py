"""Native language, safety, and project integration tests.

Every test drives the compiler executable through its public CLI and runs the
produced program. No test depends on the implementation language of the
compiler.
"""

import subprocess

from harness import (
    ROOT,
    Scratch,
    Suite,
    assert_run,
    base_env,
    check_source,
    diagnostics,
    expect_error,
)

suite = Suite()
test = suite.test

PROGRAM = '''
fn inc(x: u8): u8 {
    if x < 255 {
        return x + 1
    }
    return x
}

fn bounded(x: u8[0..10]): u8[0..11] { return x + 1 }
fn choose(active: bool): text { return if active { "λ" } else { "inactive" } }
fn quotient_large(x: u8): bool { return x != 0  and  100 / x > 1 }
fn square(x: f64): f64 { return x * x }
fn echo(x: text): text { return x }
fn show_side_effect(): bool {
    print("unreachable")
    return true
}

fn main(): i32 {
    let mut n: u8 = 0
    while n < 20 {
        n += 1
        if n < 20 {
            continue
        }
        print(n)
    }
    while true {
        print(echo(choose(quotient_large(0))))
        break
    }
    print(echo(choose(quotient_large(2))))
    print(inc(255))
    print(bounded(10))
    print(square(1.5))
    print(2 ** 8)
    print(false  and  show_side_effect())
    print(true  or  show_side_effect())
    let minimum: i64 = -9223372036854775807 - 1
    print(minimum + 9223372036854775807 == -1)
    return 7
}
'''


@test
def native_elf_and_optimization_equivalence():
    from harness import assert_x86_64_elf

    for name, release in [("debug", False), ("release", True)]:
        scratch = Scratch(PROGRAM)
        options = ["--release"] if release else []
        exe = scratch.build_binary(name, options)
        assert_x86_64_elf(exe)
        assert_run(
            exe,
            7,
            "20\ninactive\nλ\n255\n11\n2.25\n256\nfalse\ntrue\ntrue\n".encode(),
        )


@test
def record_construction_calls_and_field_checks():
    source = '''
struct Pair {
    left: i32
    right: i32
}
struct Node {
    pair: Pair
    name: text
    score: f32
}
struct Flag { value: bool }
fn make(left: i32): Node {
    return Node(Pair(left, 2), "node", 1.25)
}
fn forward(left: i32): Node {
    return make(left)
}
fn read(node: Node): i32 {
    print(node.name)
    print(node.score)
    return node.pair.left
}
fn flag(): Flag { return Flag(true) }
fn main(): i32 {
    let mut pair = Pair(3, 4)
    pair = Pair(pair.right, pair.left)
    if flag().value {
        print(pair.left)
        print(pair.right)
    }
    return read(forward(7))
}
'''
    for name, release in [("debug", False), ("release", True)]:
        scratch = Scratch(source)
        options = ["--release"] if release else []
        exe = scratch.build_binary(name, options)
        assert_run(exe, 7, b"4\n3\nnode\n1.25\n")
    for source, code in [
        ("struct Bad { child: Bad }\nfn main() {}", "E225"),
        ("struct Bad {\nchild: u8\nchild: u8\n}\nfn main() {}", "E225"),
        ("struct A { x: u8 }\nprint(A(1).missing)", "E225"),
        ('struct A { x: u8 }\nfn f(n: u8): u8 { return A(n + 1).x }', "E305"),
    ]:
        expect_error(source, code)


@test
def fixed_arrays_check_bounds_and_exclusive_arguments():
    source = '''
struct Entry {
    name: text
    value: f32
}
fn rewrite(dst: mut Entry[2], index: usize): bool {
    return array_set(dst, index, Entry("written", 2.5))
}
fn lookup(src: Entry[2], index: usize): Entry? {
    return array_get(src, index)
}
fn initializer(): Entry {
    print("fill once")
    return Entry("initial", 1.5)
}
fn main(): i32 {
    let mut entries: Entry[2] = array_fill(initializer(), 2)
    if rewrite(entries, 2) { return 1 }
    if not rewrite(entries, 1) { return 2 }
    let first = lookup(entries, 0) else { return 3 }
    let last = lookup(entries, 1) else { return 4 }
    print(first.name)
    print(last.name)
    print(last.value)
    let bytes: u8[3] = array_fill(66, 3)
    if not write_bytes(bytes) { return 5 }
    let flags = array_fill(false, 1)
    let flag = array_get(flags, 0) else { return 6 }
    print(flag)
    let scores: f32[2] = array_fill(1.25, 2)
    let score = array_get(scores, 1) else { return 7 }
    print(score)
    let _ = lookup(entries, 2) else { return 0 }
    return 8
}
'''
    for name, release in [("debug", False), ("release", True)]:
        scratch = Scratch(source)
        options = ["--release"] if release else []
        exe = scratch.build_binary(name, options)
        assert_run(exe, 0, b"fill once\ninitial\nwritten\n2.5\nBBBfalse\n1.25\n")
    for source, code in [
        ("let a = array_fill(1, 2)\narray_set(a, 0, 2)", "E210"),
        ("fn f(a: i32[2]) {}\nlet a = array_fill(1, 3)\nf(a)", "E223"),
        (
            "fn f(a: mut i32[2], b: i32[2]) {}\nlet mut a = array_fill(1, 2)\nf(a, a)",
            "E223",
        ),
        ("fn f(): i32[2] {}", "E223"),
        ("let a = array_fill(1, 0)", "E223"),
        ("fn f(x: u8) { let a = array_fill(x + 1, 2) }\nfn main() {}", "E305"),
    ]:
        expect_error(source, code)


@test
def growable_arrays_preserve_values_and_scope_boundaries():
    source = '''
struct Entry { key: usize }
fn get_first(entries: Entry[]): usize {
    let first = array_get(entries, 0) else { return 0 }
    return first.key
}
fn early(): usize {
    let mut owned: Entry[] = array_new()
    if not array_push(owned, Entry(9)) { return 0 }
    return get_first(owned)
}
fn populate(entries: mut Entry[]): bool {
    let count: usize = 120
    for index in 0..count {
        if not array_push(entries, Entry(index)) { return false }
    }
    return true
}
fn main(): i32 {
    let mut bytes: u8[] = array_new()
    if array_len(bytes) != 0 { return 1 }
    if not array_push(bytes, 255) { return 2 }
    if not array_push(bytes, 17) { return 3 }
    if not array_set(bytes, 1, 18) { return 4 }
    if array_set(bytes, 2, 90) { return 5 }
    let first = array_get(bytes, 0) else { return 6 }
    let last = array_get(bytes, 1) else { return 7 }
    if first != 255  or  last != 18  or  array_len(bytes) != 2 { return 8 }
    for i in 0..20 {
        let mut entries: Entry[] = array_new()
        if not populate(entries)  or  array_len(entries) != 120 { return 9 }
        let entry = array_get(entries, 119) else { return 10 }
        if entry.key != 119 { return 11 }
        if i == 11 { break }
        if i < 5 { continue }
    }
    if early() != 9 { return 12 }
    let _ = array_get(bytes, 2) else { return 0 }
    return 13
}
'''
    for name, release in [("debug", False), ("release", True)]:
        scratch = Scratch(source)
        options = ["--release"] if release else []
        exe = scratch.build_binary(name, options)
        assert_run(exe, 0, b"")
    for source, code in [
        ("let a: i32[] = array_new()\narray_push(a, 4)", "E210"),
        ("let mut a = array_fill(1, 2)\narray_push(a, 4)", "E223"),
        ("let a = array_new()", "E223"),
        (
            "fn f(a: mut i32[], b: i32[]) {}\nlet mut a: i32[] = array_new()\nf(a, a)",
            "E223",
        ),
        ("fn f(): i32[] {}", "E223"),
        ("let a: i32[] = array_new()\nlet b = a", "E223"),
    ]:
        expect_error(source, code)


@test
def constructed_text_outlives_its_input_and_releases_copies():
    source = '''
struct Message { value: text }
fn make(byte: u8): text? {
    let mut bytes: u8[] = array_new()
    if not array_push(bytes, 195)  or  not array_push(bytes, byte) { return none }
    return text_from_utf8(bytes)
}
fn word(byte: u8): text {
    let value = make(byte) else { return "invalid" }
    return value
}
fn wrapped(value: text): Message? {
    return some(Message(value))
}
fn main(): i32 {
    let mut first = Message(word(169))
    let second = first
    first = Message(word(182))
    let mut fixed = array_fill(first, 2)
    let mut dynamic: Message[] = array_new()
    if not array_push(dynamic, second) { return 1 }
    if not array_set(fixed, 0, second) { return 2 }
    if array_set(fixed, 2, Message(word(169))) { return 3 }
    let early = array_get(dynamic, 0) else { return 4 }
    if not array_set(dynamic, 0, first) { return 5 }
    let replaced = array_get(dynamic, 0) else { return 6 }
    let fallback = wrapped(word(169)) else { return 7 }
    print(early.value)
    print(replaced.value)
    print(fallback.value)
    let copy = array_get(fixed, 1) else { return 8 }
    print(copy.value)
    print(word(0))
    let empty: u8[] = array_new()
    let empty_text = text_from_utf8(empty) else { return 9 }
    if text_len(empty_text) != 0 { return 10 }
    let fixed_bytes: u8[1] = array_fill(33, 1)
    let punctuation = text_from_utf8(fixed_bytes) else { return 11 }
    print(punctuation)
    return 0
}
'''
    for name, release in [("debug", False), ("release", True)]:
        scratch = Scratch(source)
        options = ["--release"] if release else []
        exe = scratch.build_binary(name, options)
        assert_run(exe, 0, "é\nö\né\nö\ninvalid\n!\n".encode())


@test
def static_failures_are_diagnostic():
    cases = [
        (
            "let a: u8 = 200\nlet b: u8 = 100\nlet c: u8 = a + b",
            "E305",
            "calculated integer range exceeds the required range",
        ),
        (
            'fn f(x: u8): u8 { return 10 / x }',
            "E303",
            "integer operation could overflow, divide by zero, or shift beyond the type width",
        ),
        ('fn f(x: u8): u8 { return x << 8 }', "E303", "integer operation could overflow"),
        ('fn f(x: i8): i8 { return x / -1 }', "E303", "integer operation could overflow"),
        ('fn f(x: u8): u8 { return x + 1 }', "E305", "calculated integer range exceeds"),
        (
            "fn f(x: u8[0..5]) {}\nf(6)",
            "E305",
            "calculated integer range exceeds",
        ),
        (
            "let a: u8[0..5] = 6",
            "E305",
            "calculated integer range exceeds",
        ),
        (
            "fn f(x: bool): i32 { if x { return 3 } }",
            "E301",
            "does not return a value",
        ),
        ("fn main() {}\nprint(1)", "E201", "explicit main"),
        ("let x = 1\nx = 2", "E210", "immutable"),
        ("let x: i128 = 1", "E204", "not supported"),
        ('fn f(x: i32): u8 { return u8(x) }', "E305", "calculated integer range exceeds"),
        (
            'let name = "Tick"\nlet s = "{name..bad}"',
            "E220",
            "expected",
        ),
        ("checked_div(3, 0)", "E221", "unused optional value"),
        ("let x = some(1) else {}", "E222", "must exit"),
        ("let x = none", "E221", "expected optional type"),
    ]
    for source, code, message in cases:
        _, text = expect_error(source, code, message)
        if "main.tk:" not in text:
            raise AssertionError(f"diagnostic lacks source path: {text}")
    for malformed in [
        "let x = (",
        'print("',
        "/*",
        "let r = &mut data",
        "unsafe {}",
        "fn f() -> i32 { return 1 }",
        "print(1);",
        "let x = none?",
    ]:
        status, _, text = check_source(malformed)
        if status == 0:
            raise AssertionError(f"accepted malformed input: {malformed!r}")
        if "error[" not in text:
            raise AssertionError(f"missing diagnostic for {malformed!r}: {text}")


@test
def safety_proof_joins_paths_and_honors_budget():
    unsafe_join = (
        "fn f(flag: bool): u8 {\n"
        "        let mut x: u8 = 250\n"
        "        if flag { x = 255 }\n"
        "        return x + 1\n"
        "    }"
    )
    expect_error(unsafe_join, "E305", "calculated integer range exceeds")

    large = ""
    for i in range(320):
        large += f"let x{i} = 0\n"
    large += "if true {}\n" * 320
    expect_error(large, "E304", "could not be proven")


@test
def ranges_checked_operations_and_options():
    program = '''
fn maybe_text(on: bool): text? { return if on { some("Tick\\0native") } else { none } }
fn text_test(on: bool) {
    let greeting = maybe_text(on) else {
        print("missing")
        return
    }
    print("{{{greeting}}}")
}

fn divided(n: i64, d: i64) {
    let q = checked_div(n, d) else {
        print("cannot divide")
        return
    }
    print(q)
}

fn arithmetic(n: u64, m: u64) {
    let p = checked_mul(n, m) else {
        print("overflow")
        return
    }
    let q = checked_sub(p, 1) else {
        print("underflow")
        return
    }
    let r = checked_add(q, 2) else {
        print("overflow")
        return
    }
    print(r)
}

fn signed_arithmetic(n: i64, m: i64) {
    let p = checked_mul(n, m) else {
        print("signed overflow")
        return
    }
    print(p)
}

const upper: u8 = 255
for i in 0..12 {
    if i < 11 { continue }
    print(i + 1)
}
for j in 254..=upper {
    print(u16(j) + 1)
}
for j in upper..upper {
    print("empty range executed")
}
text_test(true)
text_test(false)
divided(-9223372036854775808, -1)
divided(0, 3)
divided(4, 0)
arithmetic(18446744073709551615, 2)
arithmetic(0, 2)
arithmetic(3, 2)
signed_arithmetic(-9223372036854775808, -1)
signed_arithmetic(-3, 2)
'''
    expected = (
        b"12\n255\n256\n{Tick\0native}\nmissing\ncannot divide\n0\ncannot divide\n"
        b"overflow\nunderflow\n7\nsigned overflow\n-6\n"
    )
    for name, cpu, release in [
        ("debug", "generic", False),
        ("release", "native", True),
    ]:
        scratch = Scratch(program)
        options = ["--cpu", cpu]
        if release:
            options.append("--release")
        exe = scratch.build_binary(name, options)
        assert_run(exe, 0, expected)


@test
def local_modules_link_and_preserve_diagnostic_paths():
    scratch = Scratch('use project.player\nprint(player.score(5))\n')
    scratch.write(
        "player.tk",
        'use project.bonus\npublic fn score(value: u8[0..50]): u16 { return u16(value) + bonus.points() }\nfn secret(): u8 { return 77 }\n',
    )
    scratch.write("bonus.tk", 'public fn points(): u16[0..99] { return 8 }\n')
    run = scratch.run_tick(["run", "main.tk"])
    if run.returncode != 0:
        raise AssertionError(f"run failed: {diagnostics(run)}")
    if run.stdout != b"13\n":
        raise AssertionError(f"unexpected output: {run.stdout!r}")

    scratch.write("main.tk", 'use project.player\nprint(player.secret())')
    result = scratch.run_tick(["check", "main.tk"])
    text = diagnostics(result)
    if result.returncode == 0 or "E_MODULE_PRIVATE" not in text or "main.tk:2" not in text:
        raise AssertionError(f"expected private-module diagnostic: {text}")

    scratch.write("bonus.tk", 'public fn points(): u16[0..99] { return 100 }\n')
    scratch.write("main.tk", 'use project.player\nprint(player.score(5))\n')
    result = scratch.run_tick(["check", "main.tk"])
    text = diagnostics(result)
    if result.returncode == 0 or "E305" not in text or "bonus.tk:1" not in text:
        raise AssertionError(f"expected range diagnostic in bonus.tk: {text}")

    scratch.write("bonus.tk", 'use project.player\npublic fn points(): u16 { return 8 }\n')
    result = scratch.run_tick(["check", "main.tk"])
    text = diagnostics(result)
    if result.returncode == 0 or "E_MODULE_CYCLE" not in text:
        raise AssertionError(f"expected cycle diagnostic: {text}")


@test
def cli_scaffolds_checks_builds_and_runs():
    scratch = Scratch()
    version = scratch.run_tick(["--version"])
    expected = b"tick " + (ROOT / "VERSION").read_bytes()
    if version.returncode or version.stdout != expected:
        raise AssertionError(f"unexpected version output: {version.stdout!r}")
    create = scratch.run_tick(["new", "hello"])
    if create.returncode != 0:
        raise AssertionError(f"new failed: {diagnostics(create)}")
    project = scratch.path / "hello"
    if scratch.run_tick(["check"], cwd=project).returncode != 0:
        raise AssertionError("scaffolded project does not check")
    run = scratch.run_tick(["run", "--release", "--", "example"], cwd=project)
    if run.returncode != 0:
        raise AssertionError(f"project run failed: {diagnostics(run)}")
    if not run.stdout.endswith(b"Hello, Tick!\n"):
        raise AssertionError(f"unexpected project output: {run.stdout!r}")
    target = scratch.run_tick(
        ["build", "--target", "riscv64-unknown-linux-gnu"], cwd=project
    )
    if target.returncode == 0:
        raise AssertionError("unsupported target accepted")
    if "unsupported native target riscv64-unknown-linux-gnu" not in diagnostics(target):
        raise AssertionError(
            f"missing unsupported-target message: {target.stdout!r} {target.stderr!r}"
        )
    lto = scratch.run_tick(["build", "--lto"], cwd=project)
    if lto.returncode != 0:
        raise AssertionError(f"--lto failed: {diagnostics(lto)}")
    clean = scratch.run_tick(["clean"], cwd=project)
    if clean.returncode != 0:
        raise AssertionError(f"clean failed: {diagnostics(clean)}")
    if not (project / "src" / "main.tk").is_file():
        raise AssertionError("clean removed the source")


@test
def process_run_and_args_work():
    scratch = Scratch()
    scratch.write(
        "child.tk",
        "fn main(): i32 {\n"
        "\tlet n = arg_count()\n"
        "\tif n == 0 { return 10 }\n"
        "\tlet s = arg_at(0) else { return 12 }\n"
        "\tif text_len(s) != 5 { return 11 }\n"
        "\tlet b0 = text_byte(s, 0) else { return 13 }\n"
        "\tlet b4 = text_byte(s, 4) else { return 14 }\n"
        "\tif b0 == 104 and b4 == 111 { return 42 }\n"
        "\treturn 15\n"
        "}\n",
    )
    build_child = scratch.run_tick(["build", "child.tk", "--backend", "native", "-o", "child"])
    if build_child.returncode != 0:
        raise AssertionError(f"child build failed: {build_child.stderr!r}")
    child_bin = scratch.path / "child"
    if not child_bin.is_file():
        raise AssertionError("child binary missing")

    child_path = str(child_bin)
    scratch.write(
        "runner.tk",
        "fn is_none_i32(x: i32?): bool {\n"
        "\tlet _ = x else { return true }\n"
        "\treturn false\n"
        "}\n"
        "fn main(): i32 {\n"
        "\tlet mut args: text[] = array_new()\n"
        '\tif not array_push(args, "hello") { return 1 }\n'
        f'\tlet r1 = process_run("{child_path}", args) else {{ return 3 }}\n'
        "\tif r1 != 42 { return 2 }\n"
        "\tlet empty: text[] = array_new()\n"
        f'\tlet r2 = process_run("{child_path}", empty) else {{ return 5 }}\n'
        "\tif r2 != 10 { return 4 }\n"
        '\tif not is_none_i32(process_run("/nonexistent_tick_binary_xyz", empty)) { return 6 }\n'
        '\tif not is_none_i32(process_run("", empty)) { return 7 }\n'
        "\tlet mut nul_bytes = zero_bytes(4)\n"
        "\tbuffer_set(nul_bytes, 0, 97)\n"
        "\tbuffer_set(nul_bytes, 1, 0)\n"
        "\tbuffer_set(nul_bytes, 2, 98)\n"
        "\tbuffer_set(nul_bytes, 3, 99)\n"
        "\tlet bad = text_from_utf8(nul_bytes) else { return 10 }\n"
        "\tif not is_none_i32(process_run(bad, empty)) { return 8 }\n"
        "\tlet mut bad_args: text[] = array_new()\n"
        "\tif not array_push(bad_args, bad) { return 11 }\n"
        '\tif not is_none_i32(process_run("/bin/true", bad_args)) { return 9 }\n'
        "\treturn 0\n"
        "}\n",
    )
    build_runner = scratch.run_tick(["build", "runner.tk", "--backend", "native", "-o", "runner"])
    if build_runner.returncode != 0:
        raise AssertionError(
            f"runner build failed: {diagnostics(build_runner)}"
        )
    result = subprocess.run(
        [str(scratch.path / "runner")], env=base_env(), capture_output=True
    )
    if result.returncode != 0:
        raise AssertionError(
            f"runner exited {result.returncode}: {result.stderr!r}"
        )


@test
def ownership_requiring_syntax_still_fails_closed():
    # `&value` and recursive structures must remain rejected. The bracketed
    # array literal is rejected in rc.1 syntax and becomes accepted when the
    # RC.2 canonical grammar lands; keep it here until then.
    for source in [
        "fn main() { let value = 1\n let reference = &value\n print(reference) }\n",
        "fn main() { let values = [1, 2]\n print(values) }\n",
        "struct Owner { value: Owner }\nfn main() {}\n",
    ]:
        expect_error(source)
