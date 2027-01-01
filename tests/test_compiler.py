"""Exercise compiler modules through the CLI and small Tick probes."""

import re
import subprocess

from harness import (
    ROOT, Scratch, Suite, assert_run, check_source, diagnostics, expect_error,
)

suite = Suite()
test = suite.test


def reject(project, code, location):
    result = project.run_tick(["check", "main.tk"])
    text = diagnostics(result)
    if result.returncode != 1 or f"error[{code}]" not in text or location not in text:
        raise AssertionError(f"expected {code} at {location}, got {text[:500]}")


@test
def rc2_canonical_binding_visibility_and_logic():
    project = Scratch('''
use project.api
fn mark(): bool {
    print(99)
    return true
}
fn result(a: bool, b: bool): i32 {
    mut value: i32 = 0
    if a and not b {
        value = 1
    } elif a or b {
        value = 2
    } else {
        value = 3
    }
    return value
}
mut count: i32 = 5
count += 1
print(count)
print(api.leaf.value())
print(result(true, false))
print(result(false, true))
print(result(false, false))
print(true or mark())
print(false and mark())
print(not false and false or true)
print(if false { 0 } elif true { 7 } else { 8 })
print(7 & 3)
print(1 != 2)
''')
    project.write("api.tk", 'public use project.leaf\n')
    project.write("leaf.tk", "public fn value(): i32 { return 42 }\n")
    output = b"6\n42\n1\n2\n3\ntrue\nfalse\ntrue\n7\n3\ntrue\n"
    for args, suffix in [((), "debug"), (("--release",), "release")]:
        assert_run(project.build_binary("canonical-" + suffix, args), 0, output)
    for source in ["mut mut x = 1", "const mut x = 1", "let and = 1",
                   "let public = 1", "let x = true and", "print(not)"]:
        expect_error(source, "E_SYNTAX")
    expect_error("let x = 1\nx = 2", "E210")


@test
def rc2_canonical_import_paths_and_qualified_types():
    project = Scratch("""
use project.facade as facade
use std.math
use std.net.http as http
use project.nested.model as model
fn identity<T>(value: T): T { return value }
let item: model.Point = model.Point(7)
print(item.x)
print(facade.inner.value())
print(identity <i32> (6))
print(math.min_i64(3, 8))
""")
    project.write("facade.tk", "public use project.nested.inner\n")
    project.write("nested/model.tk", "public struct Point { public x: i32 }\n")
    project.write("nested/inner.tk", "public fn value(): i32 { return 9 }\n")
    assert_run(project.build_binary("canonical-imports"), 0, b"7\n9\n6\n3\n")
    project.write("main.tk", "use project.math\n")
    reject(project, "E_MODULE_IO", "main.tk:1:")
    project.write("main.tk", "use std\n")
    reject(project, "E_SYNTAX", "main.tk:1:")
    project.write("main.tk", "use project.nested.\n")
    reject(project, "E_SYNTAX", "main.tk:1:")
    project.write("main.tk", "use project.nested.model\nuse project.nested.model\n")
    reject(project, "E_MODULE_DUPLICATE", "main.tk:2:")
    external = Scratch()
    external.write("outside.tk", "public fn answer(): i32 { return 1 }\n")
    (project.path / "linked").symlink_to(external.path, target_is_directory=True)
    project.write("main.tk", "use project.linked.outside\n")
    reject(project, "E_MODULE_IO", "main.tk:1:")


@test
def rc2_named_argument_source_order():
    project = Scratch("""
fn mark(value: i32): i32 {
    print(value)
    return value
}
fn show(a: i32, b: i32, c: i32 = 30) {
    print(a)
    print(b)
    print(c)
}
fn main(): i32 {
    show(b: mark(2), a: mark(1))
    show(c: mark(3), a: mark(4), b: mark(5))
    return 0
}
""")
    expected = b"2\n1\n1\n2\n30\n3\n4\n5\n4\n5\n3\n"
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, expected)


@test
def rc2_named_structure_constructors():
    project = Scratch("""
struct Point { x: i32
 y: i32 }
fn mark(value: i32): i32 {
 print(value)
 return value
}
fn main(): i32 {
    let p = Point(y: mark(2), x: mark(1))
    print(p.x)
    print(p.y)
    return 0
}
""")
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, b"2\n1\n1\n2\n")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")
    for source in [
        "struct P { x: i32\n y: i32 }\nlet p = P(1, y: 2)",
        "struct P { x: i32\n y: i32 }\nlet p = P(x: 1, x: 2)",
        "struct P { x: i32\n y: i32 }\nlet p = P(x: 1, z: 2)",
    ]:
        expect_error(source, "E224")


@test
def rc2_named_argument_aggregate_order():
    project = Scratch("""
struct Wide { label: text
 x: i32
 y: i32 }
fn number(x: i32): i32 {
    print(x)
    return x
}
fn label(x: i32): text {
    print(x)
    return "label"
}
fn result(x: i32, item: Wide, a: i32, b: i32, c: i32, d: i32, e: i32, f: i32) {
    print(x)
    print(item.label)
    print(item.x)
    print(item.y)
    print(a)
    print(b)
    print(c)
    print(d)
    print(e)
    print(f)
}
fn main(): i32 {
    result(f: number(8), item: Wide(y: number(3), label: label(1), x: number(2)),
        b: number(5), x: number(9), a: number(4), c: number(6), e: number(7), d: number(0))
    return 0
}
""")
    expected = b"8\n3\n1\n2\n5\n9\n4\n6\n7\n0\n9\nlabel\n2\n3\n4\n5\n6\n0\n7\n8\n"
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, expected)
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")


    native = Scratch('''
struct Point { x: i32
 y: i32 }
fn mark(x: i32): i32 {
    print(x)
    return x
}
export "C" fn pass(a: Point, b: i32): Point {
    print(b)
    return a
}
fn main() {
    let p = pass(b: mark(3), a: Point(y: mark(2), x: mark(1)))
    print(p.x)
    print(p.y)
}
''')
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(native.build_binary(name, options), 0, b"3\n2\n1\n3\n1\n2\n")


@test
def rc2_named_tail_call_order():
    project = Scratch("""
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
fn main() {
    print(repeat(3, 7))
}
""")
    result = project.build("tail", ["--tail-call", "--explain-opt"])
    report = diagnostics(result)
    if "--tail-call (selection): 1 transformations" not in report:
        raise AssertionError(f"missing named tail-call optimization: {report}")
    assert_run(project.path / "tail", 0, b"7\n3\n7\n2\n7\n1\n7\n")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")



@test
def rc2_explicit_c_abi_declarations():
    project = Scratch("""
extern "C" fn abs(value: i32): i32
export "C" fn square(value: i32[-100..100]): i32 {
    return 1
}
fn main() { print(abs(-7)) }
""")
    # Exported range contracts must still be rejected at the trust boundary.
    reject(project, "E_FFI", "main.tk:3:")
    project.write("main.tk", """
extern "C" fn abs(value: i32): i32
export "C" fn identity(value: i32): i32 {
    return value
}
fn main() {
    print(abs(-7))
    print(identity(9))
}
""")
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, b"7\n9\n")
    for source, code in [
        ('extern "Rust" fn f()', "E_FFI"),
        ('export "system" fn f() {}', "E_FFI"),
        ('extern "C" fn f<T>(value: T)', "E_GENERIC"),
        ('extern "C" fn f(value: text)', "E_FFI"),
        ('export "C" fn f(): i32[] {}', "E223"),
    ]:
        expect_error(source, code)


@test
def rc2_print_interpolation_field_paths():
    project = Scratch("""
struct Point { x: i32 }
struct Item { point: Point
 label: text }
fn main() {
    let item = Item(Point(42), "Tick")
    print("{{{item.label}}}: {item.point.x}")
}
""")
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, b"{Tick}: 42\n")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")

    for source, code in [
        ('let a = 1\nprint("{a..x}")', "E220"),
        ('let a = 1\nprint("{a.}")', "E220"),
        ('let a = 1\nprint("{a.x}")', "E225"),
    ]:
        expect_error(source, code)


@test
def rc2_unicode_scalar_escapes():
    project = Scratch(r"""
fn main() {
    let value = "\{\}\u{41}\u{E9}\u{1F600}\u{0}\u{10FFFF}"
    print(value)
    let name = "Tick"
    print("\{literal\} \u{7B}{name}\u{7D}")
}
""")
    expected = "{}Aé😀\0\U0010ffff\n{literal} {Tick}\n".encode()
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, expected)
    for escape in [r"\u{}", r"\u{D800}", r"\u{DFFF}", r"\u{110000}",
                   r"\u{0000000}", r"\u{G}", r"\u{1", r"\u41", r"\q"]:
        expect_error('let value = "' + escape + '"', "E_SYNTAX")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")


@test
def rc2_transparent_type_aliases_and_contracts():
    project = Scratch("""
use project.types
type Forward = Percent
type Percent = types.Percent
type Number = i32
struct Point { x: Number }
type AliasPoint = Point
fn identity(value: Forward): Percent { return value }
fn generic<T>(value: T): T { return value }
fn main(): i32 {
    let x: Forward = 90
    let p: AliasPoint = Point(42)
    print(identity(x))
    print(p.x)
    print(generic<Number>(13))
    let maybe: Number? = some(7)
    let v = maybe else { return 1 }
    print(v)
    return 0
}
""")
    project.write("types.tk", "public type Percent = u8[0..=100]\ntype Private = i32\n")
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, b"90\n42\n13\n7\n")
    project.write("main.tk", "use project.types\nlet x: types.Private = 1\n")
    reject(project, "E_MODULE_PRIVATE", "main.tk:2:")
    for source, code in [
        ("type A = B\ntype B = A", "E_TYPE_ALIAS"),
        ("type A = A", "E_TYPE_ALIAS"),
        ("type A = Missing", "E204"),
        ("type A = i32\nfn A() {}", "E202"),
        ("type A = i32\nA(1)", "E_TYPE_ALIAS"),
        ("type A = u8[0..=100]\nlet value: A = 101", "E305"),
        ("type A = u8[0..=100]\nfn f(x: A) {}\nf(101)", "E305"),
        ("type A = u8[0..=100]\nfn f(): A { return 101 }\nprint(f())", "E305"),
        ("type A = u8[0..=100]\nstruct X { value: A }", "E_TYPE_ALIAS"),
        ("type A = u8[0..=100]\nlet x: A? = none", "E_TYPE_ALIAS"),
        ('type A = u8[0..=100]\nexport "C" fn f(x: A) {}', "E_FFI"),
        ('type A = u8[0..=100]\nextern "C" fn f(): A', "E_FFI"),
        ("type A = i32[]\nstruct S { values: A }", "E223"),
        ("type A = i32[]\nfn f(): A {}", "E223"),
        ("type A = i32[]\nlet v: A? = none", "E_TYPE_ALIAS"),
        ("type A = i32\nfn f(v: ref A) {}", "E_BORROW"),
        ("type A i32", "E_SYNTAX"),
    ]:
        expect_error(source, code)


@test
def rc2_array_type_aliases():
    project = Scratch("""
use project.types
type Fixed = types.Fixed
type Dynamic = types.Dynamic
type Bytes = u8[2]
fn read(a: ref Fixed, b: Bytes): i32 {
    let x = array_get(a, 0) else { return 0 }
    let y = array_get(b, 1) else { return 0 }
    let z = checked_add(x, i32(y)) else { return 0 }
    return z
}
fn push(a: ref mut Dynamic, b: ref Fixed): bool {
    let x = array_get(b, 1) else { return false }
    return array_push(a, x)
}
fn main(): i32 {
    let a: Fixed = [10, 20]
    let b: Bytes = [u8(1), u8(2)]
    mut c: Dynamic = []
    print(read(a, b))
    if not push(c, a) { return 1 }
    let v = array_get(c, 0) else { return 2 }
    print(v)
    return 0
}
""")
    project.write("types.tk", "public type Fixed = i32[2]\npublic type Dynamic = i32[]\n")
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, b"12\n20\n")
    for source, code in [
        ("type A = i32[]\nfn f(a: ref A) { array_push(a, 1) }", "E210"),
        ("type A = i32[]\nfn f(a: ref mut A, b: ref A) {}\nmut x: A = []\nf(x, x)", "E223"),
        ("type A = u8[2]\nfn f(a: ref mut A) {}\nlet x: A = [u8(1), u8(2)]\nf(x)", "E210"),
        ("type A = i32[]\nfn f(a: ref A?) {}", "E_TYPE_ALIAS"),
        ("type A = i32[]\ntype B = A[2]", "E_TYPE_ALIAS"),
        ("type A = i32[]\nfn f(): Result<A, i32> {}", "E223"),
        ('type A = i32[]\nextern "C" fn f(a: A)', "E_FFI"),
    ]:
        expect_error(source, code)


@test
def rc2_scoped_array_borrows():
    project = Scratch("""
fn read(a: ref i32[2], b: ref i32[2]): i32 {
    let x = array_get(a, 0) else { return 0 }
    let y = array_get(b, 1) else { return 0 }
    let sum = checked_add(x, y) else { return 0 }
    return sum
}
fn put(a: ref mut i32[], b: ref i32[2]): bool {
    let x = array_get(b, 0) else { return false }
    return array_push(a, x)
}
fn main(): i32 {
    let fixed = array_fill(4, 2)
    mut values: i32[] = array_new()
    print(read(fixed, fixed))
    if not put(values, fixed) { return 1 }
    let item = array_get(values, 0) else { return 2 }
    print(item)
    return 0
}
""")
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, b"8\n4\n")
    for source, code in [
        ("fn f(a: ref mut i32[], b: ref i32[]) {}\nmut x: i32[] = array_new()\nf(x, x)", "E223"),
        ("fn f(a: ref mut i32[2]) {}\nlet x = array_fill(1, 2)\nf(x)", "E210"),
        ("fn f(a: ref i32[]) { array_push(a, 3) }", "E210"),
        ("fn f(a: ref i32) {}", "E_BORROW"),
        ("fn f(): ref i32[] {}", "E_BORROW"),
        ("let a: ref i32[] = array_new()", "E_BORROW"),
    ]:
        expect_error(source, code)


@test
def rc2_array_literals_evaluation_and_layout():
    project = Scratch("""
struct Pair {
    x: i32
    label: text
}
fn mark(n: i32): i32 {
    print(n)
    return n
}
fn pair(n: i32): Pair {
    return Pair(mark(n), "label")
}
fn generic<T>(value: T): T {
    let a: T[2] = [value, value]
    let first = array_get(a, 0) else { return value }
    return first
}
fn main(): i32 {
    let numbers = [mark(1), mark(2), mark(3),]
    let v = array_get(numbers, 1) else { return 1 }
    print(v)
    let bytes: u8[3] = [65, 66, 67]
    if not write_bytes(bytes) { return 2 }
    let records: Pair[2] = [pair(4), pair(5)]
    let item = array_get(records, 1) else { return 3 }
    print(item.label)
    print(item.x)
    mut dynamic: i32[] = []
    if not array_push(dynamic, 6) { return 4 }
    let d = array_get(dynamic, 0) else { return 5 }
    print(d)
    print(generic<i32>(7))
    return 0
}
""")
    output = b"1\n2\n3\n2\nABC4\n5\nlabel\n5\n6\n7\n"
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, output)
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")
    for source, code in [
        ("let x = []", "E223"),
        ("let x: i32[2] = [1]", "E223"),
        ("let x: i32[] = [1]", "E223"),
        ("let x: i32 = [1]", "E223"),
        ("let x = [1, true]", "E215"),
        ("let x: u8[2] = [1, 256]", "E305"),
        ("let x = [1, 2", "E_SYNTAX"),
        ("let x = [1, [2]]", "E223"),
        ("let x = [1, 2]\narray_set(x, 0, 3)", "E210"),
    ]:
        expect_error(source, code)


@test
def module_aliases_visibility_and_diamond_imports():
    project = Scratch()
    project.write("outer.tk", '''public use project.inner as nested
use project.inner as hidden
public fn call(): i32 { return 2 }
''')
    project.write("inner.tk", 'public fn value(): i32 { return 3 }\nfn secret(): i32 { return 4 }\n')
    prefix = 'use project.outer as alias\n'
    project.write("main.tk", prefix + "print(alias())\nprint(alias.nested.value())")
    assert_run(project.build_binary("aliases"), 0, b"2\n3\n")
    for call, code in [
        ("alias.hidden.value()", "E_MODULE_IMPORT"),
        ("alias.nested.secret()", "E_MODULE_PRIVATE"),
        ("alias.nested.missing()", "E_MODULE_CALL"),
        ('inner.value()', "E_MODULE_IMPORT"),
    ]:
        project.write("main.tk", prefix + f"print({call})")
        reject(project, code, "main.tk:2:")
    project.write("outer.tk", 'fn call(): i32 { return 2 }')
    project.write("main.tk", prefix + "print(alias())")
    reject(project, "E_MODULE_PRIVATE", "main.tk:2:")
    project.write("main.tk", '''use project.left
use project.right
print(left.score())
print(right.score())
''')
    project.write("left.tk", '''use project.shared
fn helper(): i32 { return shared.number() }
public fn score(): i32 {
    let absent: i32? = none
    let n = absent else { return helper() }
    return n
}
''')
    project.write("right.tk", 'use project.shared\npublic fn score(): i32 { return shared.number() }')
    project.write("shared.tk", 'public fn number(): i32 { return i32(7) }')
    assert_run(project.build_binary("diamond"), 0, b"7\n7\n")
    project.write("shared.tk", 'public fn number(): i32 { return root_helper() }')
    project.write("main.tk", 'use project.left\nfn root_helper(): i32 { return 7 }')
    reject(project, "E218", "shared.tk:1:")


@test
def module_import_errors_and_source_locations():
    use = 'use project.player\n'
    project = Scratch(use)
    reject(project, "E_MODULE_IO", "main.tk:1:")
    (project.path / "player.tk").symlink_to(Scratch().write("outside.tk", 'public fn f() {}'))
    reject(project, "E_MODULE_IO", "main.tk:1:")
    (project.path / "player.tk").unlink()
    project.write("main.tk", use * 2)
    reject(project, "E_MODULE_DUPLICATE", "main.tk:2:")
    project.write("main.tk", use)
    project.write("other.tk", use)
    for source, code, location in [
        ('use project.other', "E_MODULE_CYCLE", "other.tk:1:"),
        ("fn main() {}", "E_MODULE_BODY", "player.tk:1:"),
        ("print(1)", "E_MODULE_BODY", "player.tk:1:"),
        ('\npublic fn f(: i32 { return 1 }', "E_SYNTAX", "player.tk:2:"),
        ('\npublic fn f(value: unknown) {}', "E204", "player.tk:2:20:"),
        ('public fn i32(): i32 { return 7 }', "E202", "player.tk:1:"),
    ]:
        project.write("player.tk", source)
        reject(project, code, location)
    project.write("main.tk", 'use project.main')
    reject(project, "E_MODULE_CYCLE", "main.tk:1:")


@test
def module_depth_count_and_source_limits():
    project = Scratch('use project.m0')
    for i in range(256):
        project.write(f"m{i}.tk", f"use project.m{i + 1}")
    project.write("m255.tk", "")
    result = project.run_tick(["check", "main.tk"])
    assert result.returncode == 0, diagnostics(result)[:500]
    project.write("m255.tk", 'use project.m256')
    project.write("m256.tk", "")
    reject(project, "E_MODULE_LIMIT", "module import depth permits 256, observed at least 257")

    # Use trivia to exercise the byte limits independently of token count.
    comment = "/*" + "x" * (1 << 20) + "*/\n"
    for i in range(80):
        project.write(f"m{i}.tk", comment if i < 4 else "")
    imports = "".join(f"use project.m{i}\n" for i in range(80))
    project.write("main.tk", comment + imports + "print(42)\n")
    assert_run(project.build_binary("large"), 0, b"42\n")

    project = Scratch()
    entry = 'use project.dep as first\nuse project.dep as second\nprint(first.n())\n'
    dependency = 'public fn n(): i32 { return 7 /* γ */ }\n'
    total = len((entry + dependency).encode())
    file_size = len(entry.encode())
    project.write("main.tk", entry)
    project.write("dep.tk", dependency)

    def manifest(limits):
        project.write("project.tkc", 'project: {name: "limits", entry: "main.tk"}\n'
                      f"limits: {{{limits}}}\n")

    manifest(f"modules: 2, source-bytes: {total}, file-bytes: {file_size}")
    result = project.run_tick(["run"])
    assert result.returncode == 0 and b"7\n" in result.stdout, diagnostics(result)[:500]

    for limits, key, maximum, observed, location in [
        ("modules: 1", "modules", 1, 2, "main.tk:1:"),
        (f"source-bytes: {total - 1}", "source-bytes", total - 1, total, "main.tk:1:"),
        (f"file-bytes: {file_size - 1}", "file-bytes", file_size - 1, file_size, "main.tk:1:1:"),
    ]:
        manifest(limits)
        result = project.run_tick(["check"])
        text = diagnostics(result)
        assert result.returncode == 1 and location in text and "error[E_MODULE_LIMIT]" in text, text[:500]
        assert f"limits.{key} permits {maximum}, observed at least {observed}" in text, text[:500]

    project.write("main.tk", 'use project.dep\n')
    dependency_size = len(dependency.encode())
    manifest(f"file-bytes: {dependency_size - 1}")
    result = project.run_tick(["check"])
    text = diagnostics(result)
    assert result.returncode == 1 and "main.tk:1:" in text, text[:500]
    assert f"limits.file-bytes permits {dependency_size - 1}, observed at least {dependency_size}" in text, text[:500]

    for bad in ["0", "-2", "1.5", "2e1", "18446744073709551616"]:
        manifest(f"modules: {bad}")
        result = project.run_tick(["check"])
        assert result.returncode == 1 and "limits.modules" in diagnostics(result), diagnostics(result)[:500]


@test
def parser_spans_newlines_and_limits():
    for source, position in [
        ("let é = 0b102", "1:9"), ("é\nlet = 1", "2:5"),
        (r'let x = "\q"', "1:9"), ("while true { /* open", "1:14"), ("a @ b", "1:3"),
    ]:
        expect_error(source, "E_SYNTAX", f"main.tk:{position}:")
    for source in [
        'use module("../player")', "use module(player::child)",
        "fn f() { use module(player) }", "fn f(): i32 = player::score",
        "fn f(): i32 = player::child::score()", "let x = 1 let y = 2",
        "let x = 1; let y = 2", "# comment", "for element in collection {}",
        "const mut n = 1", "let x = o?", "let x = o else err { return }", "let none = 1",
    ]:
        expect_error(source)
    for expr in ["n", "f()"]:
        expect_error("const n = " + expr, "E_CONST")
    expect_error("const n = 1\nn = 2", "E210")
    for source in [
        "(" * 512 + "1" + ")" * 512, 'while true {' * 512 + "}" * 512,
        "1 + " * 512 + "1", "1 ** " * 512 + "1",
    ]:
        expect_error(source, "E_SYNTAX", "nesting limit")
    expect_error("/* " * 257 + " */" * 257, "E_SYNTAX", "comment nesting limit is 256")
    nested = "/* " * 256 + " */" * 256
    parens = "(" * 250 + "12" + ")" * 250
    large = Scratch("\n" * 100_001 + nested + f"\nprint({parens})\n")
    assert_run(large.build_binary("large-syntax"), 0, b"12\n")
    project = Scratch("""// first
const n: i8 = -128
let greeting = /* nested /* test */ */ "hé"
print(greeting)
print(if true { -2 ** 2 ** 3 } else { 1 + 2 * 3 })
print(0xA_B)
""".replace("\n", "\r\n"))
    assert_run(project.build_binary("precedence"), 0, "hé\n-256\n171\n".encode())


@test
def rc2_generic_literal_inference():
    project = Scratch("""
use project.helpers
fn identity<T>(value: T): T { return value }
fn choose<A, B>(first: A, second: B): B { return second }
fn select<T>(a: T, b: T): T { return b }
struct Box<T> { value: T }
export "C" fn other(value: i32): i32 { return 99 }
fn shadow(): i32 {
    let identity = other
    return identity(1)
}
fn main() {
    print(identity(12))
    print(identity(-3))
    print(identity(true))
    print(identity("Tick"))
    print(choose(second: "right", first: 42))
    print(select(1, 2))
    let item = Box(value: 7)
    print(item.value)
    print(helpers.identity(8))
    print(shadow())
}
""")
    project.write("helpers.tk", "public fn identity<T>(value: T): T { return value }")
    expected = b"12\n-3\ntrue\nTick\nright\n2\n7\n8\n99\n"
    for name, options in [("debug", ()), ("release", ("--release",))]:
        assert_run(project.build_binary(name, options), 0, expected)
    for source in [
        'fn f<T>(a: T, b: T): T { return a }\nprint(f(1, true))',
        'fn f<T>(): i32 { return 1 }\nprint(f())',
    ]:
        expect_error(source, "E_GENERIC")
    project.write("main.tk", "use project.helpers\nprint(helpers.hidden(1))")
    project.write("helpers.tk", "fn hidden<T>(value: T): T { return value }")
    reject(project, "E_MODULE_PRIVATE", "main.tk:2:")
    project.write("main.tk", "fn id<T>(x: T): T { return x }\nprint(id(3))\nprint(id<i32>(7))\n")
    project.write("project.tkc", 'project: {name: "generic-inference", entry: "main.tk"}\n'
                  'limits: {generic-instances: 1}\n')
    result = project.run_tick(["run"])
    assert result.returncode == 0 and b"3\n7\n" in result.stdout, diagnostics(result)
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)


@test
def generic_storage_and_instance_budget():
    names = [f"generic{i}" for i in range(512)] + ["g" * 4100]
    functions = "".join(f"fn {name}<T>(x: T): T {{ return x }}\n" for name in names)
    calls = "".join(f"fn use{i}(): i32 {{ return {name}<i32>({i}) }}\n" for i, name in enumerate(names))
    project = Scratch(functions + calls + "print(use512())\n")
    assert_run(project.build_binary("generic-storage"), 0, b"512\n")

    def configure(limit):
        project.write("project.tkc", 'project: {name: "generics", entry: "main.tk"}\n'
                      f"limits: {{generic-instances: {limit}}}\n")

    project.write("main.tk", 'fn id<T>(x: T): T { return x }\nprint(id<i32>(3))\nprint(id<i32>(7))\n')
    configure(1)
    result = project.run_tick(["run"])
    assert result.returncode == 0 and b"3\n7\n" in result.stdout, diagnostics(result)[:500]
    project.write("main.tk", 'fn id<T>(x: T): T { return x }\nprint(id<i32>(3))\nprint(id<u8>(7))\n')
    result = project.run_tick(["check"])
    text = diagnostics(result)
    assert result.returncode == 1 and "error[E_GENERIC]" in text, text[:500]
    assert "limits.generic-instances permits 1, observed at least 2" in text, text[:500]
    configure(2)
    result = project.run_tick(["check"])
    assert result.returncode == 0, diagnostics(result)[:500]


@test
def range_order_reachability_and_boundaries():
    project = Scratch("""fn first(): u8 {
    print("first")
    return 254
}
fn last(): u8 {
    print("last")
    return 255
}
for i in first()..=last() { print(i) }
let a: i8 = 0
for i in a..=127 { continue }
let b: u64 = 18446744073709551615
for i in b..=b { print(i) }
let c: i64 = 9223372036854775807
for i in c..=c { print(i) }
for i in 3..1 { print(1 / 0) }
""")
    assert_run(project.build_binary("ranges"), 0,
               b"first\nlast\n254\n255\n18446744073709551615\n9223372036854775807\n")
    for source, code in [
        ("for i in 0..1 { i = 3 }", "E210"),
        ("for i in 0..1 {}\nprint(i)", "E218"),
        ("let a: i8 = 0\nlet b: u8 = 1\nfor i in a..b {}", "E215"),
        ("for i in 0.0..1.0 {}", "E219"),
        ("for i in 0..1 { continue\nprint(i) }", "E208"),
        ("for i in 3..=3 { print(1 / 0) }", "E303"),
    ]:
        expect_error(source, code)


@test
def dce_keeps_live_values_and_effects():
    project = Scratch("""fn pick(flag: bool, a: u8, b: u8): u8 {
    let mut value: u8 = a
    let unused: u8 = a
    value = b
    if flag {
        let also_unused: u8 = unused | 1
        value = a
    }
    return value
}
fn side(value: u8): u8 {
    print(value)
    return value
}
fn exercise(flag: bool, value: u8) {
    let input: u8 = value
    let unused: u8 = if flag { side(input) } else { 0 }
    value | 1
    if false { print("unreachable") }
    print("reachable")
}
fn main() {
    print(pick(true, 1, 2))
    print(pick(false, 1, 2))
    let mut value: u8 = 0
    let mut unused: u8 = 0
    while value < 3 {
        unused = unused | 1
        value += 1
    }
    exercise(true, value)
}
""")
    result = project.build("dce", ["--dce", "--explain-opt"])
    if not re.search(r"--dce \(IR\): [1-9]", diagnostics(result)):
        raise AssertionError(diagnostics(result))
    assert_run(project.path / "dce", 0, b"1\n2\n3\nreachable\n")


def build_probe(name):
    project = Scratch((ROOT / "tests" / f"{name}.tk").read_text())
    # The compiler now uses explicit project imports; the probe is a project
    # rooted at its scratch entry, so stage the source modules in that root.
    for module in (ROOT / "bootstrap").glob("*.tk"):
        project.write(module.name, module.read_text())
    return project.build_binary(name, env={"TICK_STDLIB": str(ROOT / "bootstrap")})


@test
def x86_encoding_and_relative_offsets():
    expected = bytes.fromhex("""
        e819000000 0f85f5ffffff 4c8d0d00000000 488b05ffffffff e9e2ffffff
        41b9ffffffff 48c7c0ffffffff 49b9efcdab8967452301 4989c3 4c29d1
        4c0fafc2 49f7fb 48d3e3 4c8b4500 4c895c2480 498dbc2480000000
        498b4500 488913 480fbec0 400fb6ff 4d0fbfc9 0fb7f6 4d63db 4589d2
        400f94c4 400fb6e4 410f95c0 450fb6c0 f3440f100c24 66490f7ecb
        66440f6ec8 f2450f58ca f30f5ed1 440f2ed1 66410f2eca 554889e54881ec00000000 c9c3
        4881ec08000000 4881c47f000000 4881ec80000000 4881c400000080
    """)
    assert_run(build_probe("encoding_probe"), 0, b"".join(b"%d\n" % n for n in expected))


@test
def deterministic_relocatable_elf():
    project = Scratch('fn f(): i32 { return 4 }\nfn main(): i32 { return f() }')
    for output in ["a.o", "b.o"]:
        result = project.run_tick(["emit-object", "main.tk", output])
        if result.returncode:
            raise AssertionError(diagnostics(result))
    obj = (project.path / "a.o").read_bytes()
    if obj != (project.path / "b.o").read_bytes():
        raise AssertionError("non-deterministic object")
    if obj[:7] != b"\x7fELF\x02\x01\x01" or obj[16:20] != b"\x01\0\x3e\0":
        raise AssertionError("expected AMD64 ET_REL")


@test
def reciprocal_division_at_native_widths():
    source = '''use std.division
fn show(d: u64, width: u8) {
    let rule = division.magic(d, width) else {
        print("-")
        return
    }
    print(rule.multiplier)
    print(rule.shift)
}
fn main() {
'''
    expected = []
    for width in [32, 64]:
        maximum = (1 << width) - 1
        for divisor in [*range(256), maximum // 2, maximum]:
            source += f"    show({divisor}, {width})\n"
            shift = divisor.bit_length() - 1
            scale = 1 << (width + shift)
            multiplier = (scale + divisor - 1) // divisor if divisor else 0
            if divisor & (divisor - 1) and multiplier * divisor - scale <= 1 << shift:
                expected.extend([str(multiplier), str(shift)])
                for x in [*range(256), divisor - 1, divisor, maximum - 1, maximum]:
                    if (x * multiplier) >> (width + shift) != x // divisor:
                        raise AssertionError((width, x, divisor))
            else:
                expected.append("-")
    project = Scratch(source + "}\n")
    exe = project.build_binary("division", env={"TICK_STDLIB": str(ROOT / "bootstrap")})
    assert_run(exe, 0, ("\n".join(expected) + "\n").encode())


@test
def tkc_schema_interpolation_limits_and_roundtrips():
    exe = build_probe("tkc_probe")

    def parse(source, schema="any", error=None, schema_file=None):
        args = [exe, schema] if schema_file is None else [exe, schema, schema_file]
        result = subprocess.run(args, input=source.encode(), capture_output=True, timeout=30)
        text = result.stdout.decode().rstrip()
        if error:
            if result.returncode not in (8, 9) or text != error:
                raise AssertionError(f"{source[:80]!r} expected {error}, got {result.returncode} {text[:120]}")
        elif result.returncode:
            raise AssertionError(f"{source[:80]!r} rejected: {result}")
        return text

    manifest, schema = re.findall(r"```tkc\n(.*?)```", (ROOT / "docs/TKC.md").read_text(), re.S)[:2]
    formatted = parse(manifest, schema)
    if '"target": "build/hello"' not in formatted or '"timeout": 250ms' not in formatted:
        raise AssertionError(formatted)
    strings = parse(r'{ z: "$${x} $$x \uD83D\uDE00 \u0000", "$a": 1.0e+2 }')
    if not strings.startswith('{\n  "$a": 1.0e+2,') or r'"$${x} $$x 😀 \u0000"' not in strings:
        raise AssertionError(strings)
    greeting = parse('''greeting = "${user.title}: ${ready} ${timeout} ${nothing}"
user = { title: "${name} $${literal}" }
ready = true
timeout = 2s
nothing = null
name = "Tick"''')
    if '"greeting": "Tick $${literal}: true 2s null"' not in greeting:
        raise AssertionError(greeting)
    for document in [formatted, strings, greeting]:
        if parse(document) != document:
            raise AssertionError(f"unstable serialization: {document}")
    for bad in ["", "[1 2]", "[1,,2]", "{a:1,a:2}", "{a:1", "{é:1}", "{a:01}",
                "true trailing", "/* unclosed", r'"\uD800"']:
        parse(bad, error="TKC_PARSE")
    for bad in ['a="${a}"', '{a:"${b.c}", b:{c:"${a}"}}', 'a="${unknown}"',
                '{a:"${b}", b:[]}', 'a="${invalid path}"']:
        parse(bad, error="TKC_INTERPOLATION")
    ports = "{ports:[int[-1..65535]], note?:string}"
    parse("{ports:[-1,65535]}", ports)
    for bad in ["{ports:[65536]}", "{ports:[1.0]}", "{ports:[1e1]}", "{ports:[1ms]}",
                "{ports:[],note:3}", "{ports:[],typo:null}", "{}"]:
        parse(bad, ports, "TKC_VALIDATION")
    for invalid in ["int[2..1]", "[]", "{typo?:sting}", "{a:int,a?:int}"]:
        parse("{}", invalid, "TKC_SCHEMA")
    parse(str(-(1 << 127)), "int")
    parse(str((1 << 127) - 1), "int")
    parse(str(1 << 127), "int", "TKC_VALIDATION")
    parse("[" * 64 + "null" + "]" * 64)
    expansion = 'x0="' + "0123456789" * 1000 + '"\n'
    for i in range(1, 10):
        expansion += 'x%d="${x%d}${x%d}"\n' % (i, i - 1, i - 1)
    for excessive in ["[" * 65 + "null" + "]" * 65, "[" + "0," * 1_048_576 + "]",
                      " " * 8_388_609, expansion]:
        parse(excessive, error="TKC_LIMIT")
    assert parse(" " * ((1 << 20) + 1) + "42") == "42"
    large_array = parse("[" + "0," * 16_384 + "]", "[int]")
    assert large_array.count("0,") == 16_384
    project = Scratch()
    schema_file = project.write("large-schema.tks", " " * ((1 << 20) + 1) + "int")
    assert parse("42", schema_file=schema_file) == "42"
    data_file = project.write("large-config.tkc", " " * ((1 << 20) + 1) + "{value: 42}")
    result = project.run_tick(["fmt", data_file])
    assert result.returncode == 0 and b'"value": 42' in result.stdout, diagnostics(result)[:200]
    project.write("main.tk", 'print(42)\n')
    project.write("project.tkc", " " * ((1 << 20) + 1) + 'project: {name: "large", entry: "main.tk"}\n')
    result = project.run_tick(["check"])
    assert result.returncode == 0, diagnostics(result)[:200]
    parse("[" + "{}," * 8000 + "]", "[{a?:int,b?:int,c?:int,d?:int,e?:int,f?:int,g?:int,h?:int}]", "TKC_LIMIT")


@test
def rc2_aarch64_proven_region_bounds():
    import struct

    project = Scratch("""
struct Pair {
    x: i32
    y: i32
}
fn main(): i32 {
    let mut ints: i32[2] = array_fill(1, 2)
    let mut bytes: u8[2] = array_fill(2, 2)
    let mut pairs: Pair[2] = array_fill(Pair(1, 2), 2)
    let ignored1 = array_set(ints, 1, 5)
    let ignored2 = array_set(bytes, 1, 6)
    let ignored3 = array_set(pairs, 1, Pair(7, 8))
    let a = array_get(ints, 1) else { return 1 }
    let b = array_get(bytes, 1) else { return 2 }
    let c = array_get(pairs, 1) else { return 3 }
    print(a)
    print(b)
    print(c.x)
    return 0
}
""")
    # Capture the actual object produced by build; no target execution is claimed.
    linker = project.write("capture.py", """#!/usr/bin/env python3
import shutil, sys
args = sys.argv[1:]
shutil.copyfile(next(a for a in args if a.endswith('.o')), args[args.index('-o') + 1])
""")
    linker.chmod(0o755)
    def compile_object(name, opts):
        result = project.build(name, ["--target", "aarch64-linux-gnu", *opts],
                               env={"TICK_LINKER": str(linker)})
        data = (project.path / name).read_bytes()
        assert data[:6] == b"\x7fELF\x02\x01"
        shoff = struct.unpack_from("<Q", data, 40)[0]
        size, count, names = struct.unpack_from("<HHH", data, 58)
        def section(i):
            return struct.unpack_from("<IIQQQQIIQQ", data, shoff + size*i)
        strings = section(names)
        for i in range(count):
            sh = section(i)
            start = strings[4] + sh[0]
            if data[start:data.index(b"\0", start)] == b".text":
                return diagnostics(result), data[sh[4]:sh[4]+sh[5]]
        raise AssertionError("missing .text")
    def branches(code):
        return sum(w & 0xff000010 == 0x54000000 for (w,) in struct.iter_unpack("<I", code))
    _, before = compile_object("baseline", [])
    report, after = compile_object("optimized", ["--bounds-opt", "--explain-opt"])
    assert "--bounds-opt (selection): 6 transformations" in report, report
    assert branches(before) - branches(after) == 6
    project.write("main.tk", """
fn borrowed(a: i32[2], index: usize): i32 {
    let value = array_get(a, index) else { return 0 }
    return value
}
fn unknown(index: usize): i32 {
    let a: i32[2] = array_fill(1, 2)
    let mut dynamic: i32[] = array_new()
    let ignored4 = array_push(dynamic, 1)
    let ignored5 = array_get(dynamic, 0)
    let ignored6 = array_get(a, 9)
    let value = array_get(a, index) else { return 0 }
    return value
}
fn main() {
    let a: i32[2] = array_fill(1, 2)
    print(borrowed(a, 0))
    print(unknown(0))
}
""")
    _, before = compile_object("checked", [])
    report, after = compile_object("checked-opt", ["--bounds-opt", "--explain-opt"])
    assert "--bounds-opt (selection): 0 transformations" in report, report
    assert before == after


@test
def rc2_canonical_checked_cast():
    source = """
fn narrow<T>(value: i32): T? {
    return checked_cast<T>(value)
}
fn main(): i32 {
    let a = checked_cast<u8>(255) else { return 1 }
    let b = narrow<i8>(-128) else { return 2 }
    let c = checked_cast<i16>(-42.75) else { return 3 }
    print(a)
    print(b)
    print(c)
    let rejected = checked_cast<u8>(256) else { return 0 }
    return 4
}
"""
    project = Scratch(source)
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(project.build_binary(name, opts), 0, b"255\n-128\n-42\n")
    for source in ["let x = checked_cast<bool>(1)",
                   "let x = checked_cast<u8,i32>(1)",
                   "let x = checked_cast<u8>(value: 1)",
                   'let x = checked_cast<u8>("bad")']:
        expect_error(source, "E224")
    # Checkpoint 15 implemented integer checked conversions on these targets.
    project.write("main.tk", "fn narrow(value: i32): u8? { return checked_cast<u8>(value) }\nprint(narrow(1) else 0)\n")
    for target in ["aarch64-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", "cast-" + target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)
    project.write("main.tk", "let n = checked_cast<u8>(1.0)\n")
    result = project.run_tick(["emit-object", "main.tk", "float-cast-arm.o", "--target", "aarch64-linux-gnu"])
    assert "error[E_TARGET]" in diagnostics(result), diagnostics(result)


@test
def rc2_compile_time_cpu_predicates():
    project = Scratch("""
fn identity<T>(x: T): T { return x }
fn default_code(n: i32 = if target.cpu == "generic" { 11 } else { 22 }): i32 {
    return n
}
fn main() {
    if target.cpu == "generic" and target.os == linux {
        print(identity<i32>(default_code()))
    } elif target.cpu == "x86-64-v1" {
        print(default_code())
    } else {
        missing_generic<i32>(0)
    }
    print(target.cpu != "generic")
}
""")
    cache = str(project.path / "objects")
    for i, (cpu, output) in enumerate([("generic", b"11\nfalse\n"), ("x86-64-v1", b"22\ntrue\n"),
                                      ("generic", b"11\nfalse\n")]):
        name = f"cpu-{i}"
        result = project.build(name, ["--cpu", cpu], env={"TICK_CACHE_DIR": cache})
        assert ("cache hit" in diagnostics(result)) == (i == 2), diagnostics(result)
        assert_run(project.path / name, 0, output)
    expect_error('if target.cpu == "unknown-cpu" { print(1) }', "E_TARGET")
    expect_error('if target.cpu < "generic" { print(1) }', "E_TARGET")


@test
def rc2_compile_time_constants():
    project = Scratch("""
const total = block * 2
const block = 4096
const label = "Tick"
const flag = total == 8192 and not false
fn sum(): i32 {
    const result = next + base
    const next = 5
    const base = 10
    if true {
        const base = 2
        print(base)
    }
    return result
}
print(total)
print(label)
print(flag)
print(sum())
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(project.build_binary(name, opts), 0, b"8192\nTick\ntrue\n2\n15\n")
    for source in ["const a = b\nconst b = a", "const a = a",
                   "let x = 1\nconst a = x", "const a = 1 / 0",
                   "const a: u8 = 255 + 1", "const a: u8[0..=5] = 6",
                   "fn f(): i32 { return 1 }\nconst a = f()"]:
        expect_error(source, "E_CONST")
    expect_error("const a = 1\nconst a = 2", "E207")
    expect_error("const a = 1\na = 2", "E210")
    module = Scratch("""
use project.values
const limit = 12
fn result(n: i32 = limit): i32 { return n }
fn main() {
    print(result())
    print(values.answer())
}
""")
    module.write("values.tk", "const next = factor * 2\nconst factor = 21\npublic fn answer(): i32 { return next }\n")
    assert_run(module.build_binary("module"), 0, b"12\n42\n")


@test
def rc2_public_constants_and_reexports():
    project = Scratch("""
use project.facade as api
const answer = api.inner.value + 1
fn defaulted(n: i32 = api.inner.value): i32 { return n }
fn main() {
    print(answer)
    print(api.inner.value)
    print(defaulted())
}
""")
    project.write("facade.tk", "public use project.inner\n")
    project.write("inner.tk", "public const value = factor * 2\nconst factor = 20\n")
    assert_run(project.build_binary("public-const"), 0, b"41\n40\n40\n")
    project.write("inner.tk", "const value = 40\n")
    result = project.run_tick(["check", "main.tk"])
    assert "E_MODULE_PRIVATE" in diagnostics(result), diagnostics(result)


@test
def rc2_optional_binding_expression_fallback():
    project = Scratch("""
fn maybe(flag: bool): i32? {
    print(1)
    if flag { return some(7) }
    return none
}
fn fallback(): i32 {
    print(2)
    return 9
}
let left: i32 = maybe(true) else fallback()
let right = maybe(false) else fallback()
print(left)
print(right)
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(project.build_binary(name, opts), 0, b"1\n1\n2\n7\n9\n")
    expect_error('let value = 4 else 5', "E221")
    expect_error('let value = some(4) else "wrong"', "E215")

    managed = Scratch("""
fn make(byte: u8): text? {
    let mut bytes: u8[] = array_new()
    if not array_push(bytes, 195) or not array_push(bytes, byte) { return none }
    return text_from_utf8(bytes)
}
fn word(byte: u8): text {
    let result = make(byte) else "invalid"
    return result
}
print(word(169))
print(word(0))
""")
    assert_run(managed.build_binary("managed", ["--release"]), 0, "é\ninvalid\n".encode())


@test
def rc2_dependent_defaults():
    project = Scratch('''
use project.api
fn mark(x: i32[0..=10]): i32[0..=10] {
    print(x)
    return x
}
fn main(): i32 {
    let base = 99
    print(api.calculate(z: mark(7), x: mark(2)))
    print(api.calculate(3))
    print(api.calculate(4, y: 8))
    print(api.calculate(5, y: 9, z: 11))
    return 0
}
''')
    project.write("api.tk", '''
const base: i32 = 10
public fn calculate(x: i32[0..=10], y: i32[0..=20] = x + base, z: i32 = y): i32 {
    print(y)
    return z
}
''')
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(project.build_binary(name, opts), 0, b"7\n2\n12\n7\n13\n13\n8\n8\n9\n11\n")
    for params in ["a: i32 = a", "a: i32 = b, b: i32", "a: i32 = missing()"]:
        expect_error(f"fn bad({params}): i32 {{ return a }}\nfn main(): i32 {{ return 0 }}", "E224")
    extra = Scratch("""
fn show(items: i32[2], first: i32 = 4, second: i32 = first) {
    print(array_len(items))
    print(second)
}
fn main(): i32 {
    let values: i32[2] = [1, 2]
    show(values)
    print(arg_count())
    return 0
}
""")
    assert_run(extra.build_binary("forward", ["--release"]), 0, b"2\n4\n0\n")


@test
def rc2_general_optional_fallback():
    project = Scratch("""
fn maybe(x: i32): i32? {
    print(x)
    if x == 0 { return none }
    return some(x)
}
fn choose(): i32 {
    return maybe(0) else maybe(3) else 99
}
fn main(): i32 {
    if (maybe(2) else choose()) != 2 { return 1 }
    print(choose())
    print(maybe(0) else 2 + 4)
    return 0
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(project.build_binary(name, opts), 0, b"2\n0\n3\n3\n0\n6\n")
    expect_error('print(5 else 6)', "E221")
    expect_error('print(some(1) else "bad")', "E215")
    wide = Scratch("""
struct Pair {
    a: i32
    b: i32
}
fn pair(ok: bool): Pair? {
    if ok { return some(Pair(7, 9)) }
    return none
}
fn label(ok: bool): text? {
    if ok { return some("yes") }
    return none
}
fn main(): i32 {
    print((pair(true) else Pair(1, 2)).a)
    print((pair(false) else Pair(1, 2)).b)
    print(label(true) else "no")
    print(label(false) else "no")
    return 0
}
""")
    assert_run(wide.build_binary("wide", ["--release"]), 0, b"7\n2\nyes\nno\n")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu",
                   "i686-linux-gnu", "i686-pc-windows-gnu"]:
        for sample in [project, wide]:
            result = sample.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
            if result.returncode != 0:
                raise AssertionError(f"{target}: {diagnostics(result)}")


@test
def rc2_array_access():
    sample = Scratch("""
fn read(items: i32[3], i: usize): i32 {
    return items[i]
}
fn main(): i32 {
    let items = [10, 20, 30]
    print(items.len())
    print(items[0])
    print(read(items, 2))
    print(items.get(3) else 44)
    let bytes: u8[2] = [5, 6]
    print(bytes[1])
    return 0
}
""")
    dynamic = Scratch("""
mut values: i32[] = []
if not values.push(7) { return }
print(values.len())
print(values[0])
print(values.pop() else 0)
print(values.get(0) else 9)
""")
    trap = Scratch("let a = [1, 2]\nprint(a[2])")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"3\n10\n30\n44\n6\n")
        assert_run(dynamic.build_binary(name, opts), 0, b"1\n7\n7\n9\n")
        result = subprocess.run([trap.build_binary(name, opts)], cwd=trap.path, capture_output=True, timeout=5)
        assert result.returncode < 0, result
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu", "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        if result.returncode != 0:
            raise AssertionError(f"{target}: {diagnostics(result)}")
    expect_error("let x = [1, 2]\nprint(x[true])", "E215")
    expect_error("let x: i32[] = []\nx.push(1)", "E210")


@test
def rc2_sequence_iteration():
    sample = Scratch("""
fn visit(items: i32[3]) {
    for item in items {
        if item == 2 { continue }
        print(item)
    }
}
fn main(): i32 {
    let fixed = [1, 2, 3]
    visit(fixed)
    mut words: text[] = []
    for word in words { return 1 }
    if not words.push("hello") or not words.push("world") { return 2 }
    for word in words {
        print(word)
        break
    }
    if not words.push("!") { return 3 }
    for word in words { print(word) }
    return 0
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"1\n3\nhello\nhello\nworld\n!\n")
    expect_error("mut a: i32[] = []\nfor x in a { a.push(x) }", "E210")
    expect_error("let a = 1\nfor x in a { print(x) }", "E223")

@test
def rc2_index_assignment():
    sample = Scratch("""
fn index(): usize {
    print(1)
    return 0
}
fn value(): i32 {
    print(2)
    return 7
}
fn update(items: ref mut i32[2]) {
    items[index()] ^= value()
}
fn main(): i32 {
    mut items = [3, 4]
    items[index()] = value()
    update(items)
    print(items[0])
    mut bytes: u8[2] = [0, 1]
    bytes[1] = 42
    print(bytes[1])
    return 0
}
""")
    dynamic = Scratch("""
mut items: i32[] = []
if not items.push(5) { return }
items[0] ^= 3
print(items[0])
""")
    trap = Scratch("mut a = [1, 2]\na[2] = 5\nprint(99)")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"1\n2\n1\n2\n0\n42\n")
        assert_run(dynamic.build_binary(name, opts), 0, b"6\n")
        result = subprocess.run([trap.build_binary(name, opts)], cwd=trap.path,
                                capture_output=True, timeout=5)
        assert result.returncode < 0 and b"99" not in result.stdout, result
    expect_error("let a = [1, 2]\na[0] = 3", "E210")
    expect_error("mut a = [1, 2]\na[true] = 3", "E215")
    expect_error("mut a = [1, 2]\na[0] = true", "E215")
    expect_error("fn f(a: ref i32[2]) { a[0] = 3 }", "E210")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu", "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_zero_initialized_buffers():
    sample = Scratch("""
type Bytes = u8[4]
fn main(): i32 {
    mut bytes: Bytes
    mut ints: i32[3]
    print(bytes[3])
    print(ints[2])
    bytes[2] = 255
    ints[1] = -7
    print(bytes[2])
    print(ints[1])
    return 0
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"0\n0\n255\n-7\n")
    expect_error("let a: u8[4]", "E_SYNTAX")
    expect_error("mut a: i32", "E223")
    expect_error("mut a: i32[]", "E223")
    expect_error("mut a: text[2]", "E223")
    for target in ["x86_64-pc-windows-gnu", "aarch64-linux-gnu", "i686-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)


@test
def rc2_generic_array_body():
    sample = Scratch("""
fn pick<T>(value: T, fallback: T): T {
    mut items = [1, 2]
    items[0] = 5
    if (items.get(0) else 0) == 5 { return value }
    return fallback
}
print(pick<i32>(12, 99))
""")
    assert_run(sample.build_binary("generic"), 0, b"12\n")

@test
def rc2_record_field_assignment():
    sample = Scratch("""
struct Point {
    x: i32
    y: i32
}
struct Container {
    point: Point
    name: text
}
fn new_name(): text {
    print(99)
    return "new"
}
fn main(): i32 {
    mut item = Container(Point(1, 2), "old")
    item.point.x = 10
    item.point.y ^= 3
    item.name = new_name()
    print(item.point.x)
    print(item.point.y)
    print(item.name)
    return 0
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"99\n10\n1\nnew\n")
    expect_error("struct P { x: i32 }\nlet p = P(3)\np.x = 4", "E210")
    expect_error("struct P { x: i32 }\nmut p = P(3)\np.x = true", "E215")
    expect_error("struct P { x: i32 }\nmut p = P(3)\np.missing = 4", "E225")

@test
def rc2_try_propagation():
    sample = Scratch("""
fn load(ok: bool): Result<i32, text> {
    if not ok { return error("missing") }
    return 7
}
fn consume(ok: bool): Result<text, text> {
    let value = try load(ok)
    print(value)
    return "done"
}
fn main(): i32 {
    let good = consume(true) else error err { return 1 }
    print(good)
    let bad = consume(false) else error err {
        print(err)
        return 0
    }
    return 2
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"7\ndone\nmissing\n")
    expect_error("fn f(): Result<i32, text> { return 1 }\nlet value = try f()", "E_RESULT")
    expect_error("fn f(): Result<i32, text> { return 1 }\nfn g(): Result<i32, i32> { let x = try f()\nreturn x }", "E_RESULT")

@test
def rc2_generic_binding_inference():
    sample = Scratch("""
fn id<T>(value: T): T { return value }
fn select<T>(a: T, b: T): T { return b }
fn nested<T>(value: T): T { return id(value) }
fn from_parameter(value: u64): u64 { return id(value) }
let top = 4
print(id(top))
let value: u64 = 11
print(select(value, 12))
print(from_parameter(value))
print(nested<u64>(value))
if true {
    let value = "inner"
    print(id(value))
}
print(id(value))
""")
    assert_run(sample.build_binary("generic"), 0, b"4\n12\n11\n11\ninner\n11\n")
    expect_error("fn id<T>(a: T, b: T): T { return a }\nlet a: i64 = 1\nlet b: u64 = 2\nprint(id(a, b))", "E_GENERIC")

@test
def rc2_nested_generic_records():
    sample = Scratch("""
struct Box<T> { value: T }
struct Pair<A, B> {
    first: A
    second: B
}
fn id<T>(value: T): T { return value }
fn main() {
    let inner = Box<i32>(7)
    let outer: Box<Box<i32>> = Box<Box<i32>>(inner)
    let copied = id<Box<Box<i32>>>(outer)
    print(copied.value.value)
    let pair: Pair<Box<i32>, Box<text>> = Pair<Box<i32>, Box<text>>(inner, Box<text>("hi"))
    print(pair.first.value)
    print(pair.second.value)
}
""")
    assert_run(sample.build_binary("nested"), 0, b"7\n7\nhi\n")

@test
def rc2_enum_and_exhaustive_match():
    sample = Scratch("""
use project.states
enum Status {
    Ready
    case Loading(percent: i32)
    case Failed(reason: text, code: i32)
}
fn describe(status: Status): i32 {
    match status {
        case Status.Ready { return 1 }
        case Status.Loading(value) { return value }
        case Status.Failed(reason, code) {
            print(reason)
            return code
        }
    }
}
fn main(): i32 {
    print(describe(Status.Ready))
    print(describe(Status.Loading(7)))
    print(describe(Status.Failed(code: 9, reason: "error")))
    mut count = 0
    let remote = states.State.Active(3)
    match remote {
        case states.State.Inactive { count = 1 }
        case states.State.Active(value) { count = value }
    }
    print(count)
    return 0
}
""")
    sample.write("states.tk", "public enum State { Inactive Active(value: i32) }")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"1\n7\nerror\n9\n3\n")
    expect_error("enum E { A B }\nlet v = E.A\nmatch v { case E.A { print(1) } }", "E_MATCH")
    expect_error("enum E { A B }\nlet v = E.A\nmatch v { case E.A { print(1) } case E.A { print(2) } }", "E_MATCH")
    expect_error("enum E { A(x: i32) }\nlet v = E.A", "E_ENUM")
    expect_error("enum E { A(x: i32) }\nlet v = E.A(true)", "E215")
    expect_error("enum E { A A }\nlet v = E.A", "E_ENUM")

@test
def rc2_field_visibility_and_construction():
    sample = Scratch("""
use project.model
let value = model.make()
print(value.visible)
print("{value.visible}")
mut copy = value
copy.visible = 7
print(copy.visible)
""")
    sample.write("model.tk", """public struct Record {
    public visible: i32
    hidden: text
}
public fn make(): Record { return Record(4, "hidden") }
""")
    assert_run(sample.build_binary("visible"), 0, b"4\n4\n7\n")
    for body in [
        "let value = model.make()\nprint(value.hidden)",
        "mut value = model.make()\nvalue.hidden = \"x\"",
        "let value = model.make()\nprint(\"{value.hidden}\")",
        "let value = model.Record(4, \"private\")",
    ]:
        sample.write("main.tk", "use project.model\n" + body)
        reject(sample, "E_MODULE_PRIVATE", "main.tk:")


@test
def rc2_text_interpolation_values():
    sample = Scratch("""
struct Item {
    number: i64
    title: text
}
fn render(item: Item, ok: bool, f: f64): text {
    return "{{{item.title}}} {item.number} {ok} {f}"
}
fn main() {
    let item = Item(-9223372036854775808, "Тік")
    let result = render(item, true, 1.25)
    print(result)
    let empty = ""
    let value: u64 = 18446744073709551615
    let second = "{empty}{value} {empty}"
    print(second)
    print(text_len(second))
    let copy = result
    print(copy)
}
""")
    expected = "{Тік} -9223372036854775808 true 1.25\n18446744073709551615 \n21\n{Тік} -9223372036854775808 true 1.25\n".encode()
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, expected)
    result = sample.run_tick(["emit-object", "main.tk", "windows.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)

@test
def rc2_defer_scope_exit():
    sample = Scratch("""
fn log(value: i32) { print(value) }
fn sample(value: bool): i32 {
    mut number = 1
    defer log(number)
    number = 2
    if value {
        defer log(3)
        defer log(4)
        return number
    }
    for i in 0..3 {
        defer print(i)
        if i == 1 { continue }
        if i == 2 { break }
    }
    defer log(5)
    return number
}
fn main() {
    print(sample(true))
    print(sample(false))
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"4\n3\n2\n2\n0\n1\n2\n5\n2\n2\n")
    expect_error("fn value(): i32 { return 3 }\ndefer value()", "E215")
    expect_error("defer 3", "E_SYNTAX")

@test
def rc2_array_insert_remove_capacity():
    sample = Scratch("""
fn main() {
    mut values: i32[] = []
    print(values.insert(0, 10))
    print(values.insert(0, 5))
    print(values.insert(2, 20))
    print(values.insert(8, 70))
    print(values.capacity() >= values.len())
    print(values.remove(1) else 0)
    print(values.remove(5) else 0)
    print(values[0])
    print(values[1])
    print(values.remove(0) else 0)
    print(values.remove(0) else 0)
    print(values.remove(0) else 0)
    mut bytes: u8[] = []
    print(bytes.insert(0, 65))
    print(bytes.insert(0, 66))
    print(bytes.remove(1) else 0)
    print(bytes.remove(0) else 0)
    mut words: text[] = []
    let name = "Tick"
    let owned = "hello {name}"
    print(words.insert(0, owned))
    print(words.insert(0, "{name}"))
    print(words.insert(20, "{owned}"))
    print(words.remove(1) else "missing")
    print(words.remove(0) else "missing")
    print(owned)
}
""")
    output = b"true\ntrue\ntrue\nfalse\ntrue\n10\n0\n5\n20\n5\n20\n0\ntrue\ntrue\n65\n66\ntrue\ntrue\nfalse\nhello Tick\nTick\nhello Tick\n"
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, output)
    expect_error("let data: i32[] = []\nprint(data.insert(0, 1))", "E210")
    expect_error("mut data = [1, 2]\nlet x = data.remove(0)", "E223")
    result = sample.run_tick(["emit-object", "main.tk", "windows.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)

@test
def rc2_safe_function_values():
    sample = Scratch("""
struct Item { value: text }
fn double(value: i32[0..100]): i32 { return value * 2 }
fn identity(value: i32 = 1): i32 { return value }
fn title(value: text): Item { return Item(value) }
fn apply(operation: fn(i32): i32, value: i32): i32 {
    return operation(value)
}
fn argc(): usize { return arg_count() }
fn main() {
    let operation: fn(i32): i32 = identity
    print(operation(12))
    print(apply(identity, 15))
    let f = title
    let name = "Tick"
    let item = f("hello {name}")
    print(item.value)
    let count: fn(): usize = argc
    print(count())
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"12\n15\nhello Tick\n0\n")
    expect_error("fn f(x: i32): i32 { return x }\nlet operation: fn(bool): i32 = f", "E215")
    expect_error("fn f(x: i32): i32 { return x }\nlet operation: extern fn(i32): i32 = f", "E215")
    expect_error("let operation: fn(i32): i32 = 1", "E215")
    result = sample.run_tick(["emit-object", "main.tk", "windows.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)

@test
def rc2_typed_variadics():
    sample = Scratch("""
fn sum(first: i32, values: i32...): i32 {
    mut result = first
    for value in values {
        result = checked_add(result, value) else 0
    }
    return result
}
fn options(a: i32 = 10, b: i32 = 20, values: i32...): i32 {
    return checked_add(checked_add(a, b) else 0, (checked_cast<i32>(values.len()) else 0)) else 0
}
fn show(values: text...): text {
    for value in values { print(value) }
    return values.get(0) else "empty"
}
fn bytes(values: u8...): usize {
    for value in values { print(value) }
    return values.len()
}
fn mark(value: i32): i32 { print(value) return value }
fn main() {
    print(sum(10))
    print(sum(first: 10))
    print(options())
    print(options(b: 5))
    print(options(b: 7, a: 3))
    print(options(1, 2, 3, 4))
    print(sum(mark(1), mark(2), mark(3)))
    let name = "Tick"
    print(show("hello {name}", name))
    print(show())
    print(bytes(65, 66, 67))
}
""".replace("print(value) return value", "print(value)\nreturn value"))
    output = b"10\n10\n30\n15\n10\n5\n1\n2\n3\n6\nhello Tick\nTick\nhello Tick\nempty\n65\n66\n67\n3\n"
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, output)
    expect_error("fn f(values: i32...) { print(values.len()) }\nf(true)", "E215")
    expect_error("fn f(values: i32...) { values[0] = 3 }\nf(1)", "E210")
    result = sample.run_tick(["emit-object", "main.tk", "windows.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)

@test
def rc2_slice_views():
    sample = Scratch("""
fn first(values: i32[...]): i32 {
    return values[0]
}
fn update(values: ref mut i32[...]) {
    values[0] = 42
}
fn main(): i32 {
    mut items: i32[4] = [1, 2, 3, 4]
    if true {
        let part = items[1..3]
        if part.len() != 2 { return 1 }
        if first(part) != 2 { return 2 }
        let sub = part[1..=1]
        if sub[0] != 3 { return 3 }
    }
    if true {
        let part: ref mut i32[...] = items[1..=2]
        update(part)
        if true {
            let sub: ref mut i32[...] = part[1..2]
            sub[0] = 8
        }
        if part[1] != 8 { return 7 }
        if true {
            let sub = part[0..1]
            if sub[0] != part[0] { return 8 }
        }
        part[1] = 10
    }
    if items[1] != 42 { return 4 }
    if items[2] != 10 { return 5 }
    mut grow: i32[] = []
    grow.push(23)
    grow.push(24)
    let part = grow.slice(0, 2)
    if part[1] != 24 { return 6 }
    return 0
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"")
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)
    for source in [
        "mut a: i32[2] = [1, 2]\nlet v = a[0..1]\na[0] = 3",
        "mut a: i32[2] = [1, 2]\nlet v: ref mut i32[...] = a[0..1]\nprint(a[0])",
        "mut a: i32[] = []\nlet v = a[0..0]\na.push(5)",
        "mut a: i32[2] = [1, 2]\nlet v: ref mut i32[...] = a[0..2]\nlet sub = v[0..1]\nv[0] = 3",
        "mut a: i32[2] = [1, 2]\nlet v: ref mut i32[...] = a[0..2]\nlet sub: ref mut i32[...] = v[0..1]\nprint(v[0])",
        "mut a: i32[2] = [1, 2]\nlet v: ref mut i32[...] = a[0..1]\nv.push(3)",
    ]:
        expect_error(source, "E_BORROW")
    trap = Scratch("let a = [1, 2]\nlet v = a[0..3]\nprint(v.len())")
    binary = trap.build_binary("invalid")
    assert subprocess.run([str(binary)], capture_output=True).returncode < 0

@test
def rc2_unicode_char_values():
    sample = Scratch(r"""
fn identity(a: char): char { return a }
let letter = 'Ї'
let values: char[3] = ['a', '中', '\u{1f680}']
print(identity(letter))
print(values[1])
print(values[2])
print(letter == 'Ї')
print(letter < 'Я')
print("letter {letter}")
let text = "AЇ中😀"
print(text_char(text, 0) else '?')
print(text_char(text, 1) else '?')
print(text_char(text, 2) else '?')
print(text_char(text, 3) else '?')
print(text_char(text, 4) else '?')
print(text_char("", 0) else '?')
""")
    expected = "Ї\n中\n🚀\ntrue\ntrue\nletter Ї\nA\nЇ\n中\n😀\n?\n?\n".encode()
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, expected)
    for source in ["let a = ''", "let a = 'xy'", r"let a = '\u{d800}'", r"let a = '\u{110000}'"]:
        expect_error(source)
    expect_error("let a: char = 65", "E215")
    expect_error("let a = 'a' + 'b'", "E216")

@test
def rc2_declared_record_methods():
    sample = Scratch("""
struct Point {
    x: i32
    label: text
    fn read(self): i32 { return self.x }
    fn name(ref self): text { return self.label }
    fn set(ref mut self, value: i32, label: text = "new") {
        self.x = value
        self.label = label
    }
    fn change(ref mut self): i32 {
        self.label = "changed"
        return 42
    }
    fn apply(ref mut self) {
        self.x = self.change()
    }
}
struct Other {
    x: i32
    fn read(self): i32 { return self.x }
}
mut p = Point(1, "old")
let q = Other(9)
print(p.read())
print(q.read())
p.set(2)
print(p.read())
print(p.name())
p.apply()
print(p.read())
print(p.name())
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"1\n9\n2\nnew\n42\nchanged\n")
    expect_error("struct A { x: i32\nfn set(ref mut self) { self.x = 1 }\n}\nlet a = A(0)\na.set()", "E_BORROW")
    expect_error("struct A { x: i32\nfn set(ref self) { self.x = 1 }\n}\nlet a = A(0)\na.set()", "E210")
    expect_error("struct A { x: i32\nfn val(self): i32 { return self.x }\nfn val(self): i32 { return self.x }\n}", "E_METHOD")

@test
def rc2_native_layout_attributes():
    sample = Scratch("""
@packed
struct Packet {
    tag: u8
    payload: u32
}
@layout(packed)
@align(8)
struct Aligned {
    tag: u8
    payload: u32
}
extern "C" fn exchange(value: Packet): Packet
extern "C" fn check_aligned(value: Aligned): u32
export "C" fn tick_change(value: Packet): Packet {
    return Packet(value.tag, 100)
}
fn measure<T>(): usize { return native_size<T>() }
fn main(): i32 {
    if native_size<Packet>() != 5 or native_align<Packet>() != 1 { return 3 }
    if native_size<Aligned>() != 8 or native_align<Aligned>() != 8 { return 4 }
    if native_size<u32>() != 4 or native_align<u64>() != 8 { return 5 }
    if measure<Packet>() != 5 { return 6 }
    let p = exchange(Packet(7, 53))
    if p.tag != 7 or p.payload != 100 { return 1 }
    if check_aligned(Aligned(5, 80)) != 80 { return 2 }
    return 0
}
""")
    sample.write("helper.c", """
#include <stdint.h>
typedef struct __attribute__((packed)) { uint8_t tag; uint32_t payload; } Packet;
typedef struct __attribute__((packed, aligned(8))) { uint8_t tag; uint32_t payload; } Aligned;
extern Packet tick_change(Packet value);
Packet exchange(Packet value) {
    if(value.tag != 7 || value.payload != 53) return (Packet){0,0};
    return tick_change(value);
}
uint32_t check_aligned(Aligned value) { return value.tag == 5 ? value.payload : 0; }
""")
    result = sample.run_tick(["emit-object", "main.tk", "tick.o"])
    assert result.returncode == 0, diagnostics(result)
    linked = subprocess.run(["cc", "tick.o", "helper.c", "-o", "probe"], cwd=sample.path, capture_output=True)
    assert linked.returncode == 0, linked.stderr
    assert_run(sample.path / "probe", 0, b"")
    expect_error("@packed\nstruct A { name: text }", "E_ATTRIBUTE")
    expect_error("@align(3)\nstruct A { x: i32 }", "E_ATTRIBUTE")
    expect_error("@unknown\nstruct A { x: i32 }", "E_ATTRIBUTE")


@test
def rc2_generic_expression_inference():
    sample = Scratch("""
fn identity<T>(value: T): T { return value }
fn choose<T>(a: T, b: T): T { return a }
fn value(): u16 { return 42 }
struct Pair { a: u16 }
let result = 20 + 22
let p = Pair(42)
print(identity(result))
print(identity(value()))
print(identity(p.a))
print(identity(identity(42)))
print(identity(if true { 42 } else { 43 }))
print(choose(u16(42), 1))
print(identity('Ї'))
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"42\n42\n42\n42\n42\n42\n" + "Ї\n".encode())

@test
def rc2_generic_record_methods():
    sample = Scratch("""
struct Cell<T> {
    value: T
    fn get(ref self): T { return self.value }
    fn set(ref mut self, value: T) { self.value = value }
    fn copy(self): Cell { return self }
}
mut first = Cell<i32>(42)
mut second = Cell<text>("old")
first.set(23)
second.set("hi")
print(first.copy().value)
print(second.get())
print(first.get())
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"23\nhi\n23\n")


@test
def rc2_function_attributes():
    sample = Scratch("""
@inline
fn id(value: i32): i32 { return value }
@cold
fn slow(value: i32): i32 { return value }
@deprecated
fn old(): i32 { return 42 }
@no_mangle
fn exact_name(value: i32): i32 { return value }
fn main() {
    print(id(1))
    print(slow(2))
    print(old())
}
""")
    result = sample.run_tick(["emit-object", "main.tk", "main.o"])
    assert result.returncode == 0, diagnostics(result)
    assert b"W_DEPRECATED" in result.stdout + result.stderr
    symbols = subprocess.run(["nm", "main.o"], cwd=sample.path, capture_output=True)
    assert symbols.returncode == 0 and b" T exact_name" in symbols.stdout
    binary = sample.build_binary("probe", ["--release", "--lto"])
    assert_run(binary, 0, b"1\n2\n42\n")
    expect_error("@inline\n@cold\nfn f() {}", "E_ATTRIBUTE")
    expect_error("@no_mangle\nfn main() {}", "E_ATTRIBUTE")

@test
def rc2_generic_parameter_tuples():
    sample = Scratch("""
struct Quartet<A, B, C, D> {
    a: A
    b: B
    c: C
    d: D
    fn last(ref self): D { return self.d }
}
struct Wrap<T> { inner: T }
fn last<A, B, C, D>(a: A, b: B, c: C, d: D): D { return d }
fn wrap<A, B, C, D>(a: A, b: B, c: C, d: D): Wrap<Quartet<A, B, C, D>> {
    return Wrap<Quartet<A, B, C, D>>(Quartet<A, B, C, D>(a, b, c, d))
}
fn first<T>(values: ref T[2]): T { return values[0] }
fn first_dynamic<T>(values: ref T[]): T { return values[0] }
fn choose<T>(items: T...): T { return items[0] }
fn fallback<T>(a: T, items: T...): T { return items.get(0) else a }
let x: Quartet<u8, text, bool, i32> = Quartet<u8, text, bool, i32>(7, "yes", true, 42)
print(x.a)
print(x.b)
print(x.last())
print(last(1, "x", true, 'Ї'))
print(last<i32, text, bool, i32>(1, "x", true, 9))
let nested = wrap(1, "x", true, 18)
print(nested.inner.d)
print(choose(6, 7, 8))
print(choose("hi", "bye"))
print(fallback(19))
print(fallback(19, 20))
let pair = [23, 24]
let explicit: u16[2] = [25, 26]
mut dynamic: i32[] = []
dynamic.push(27)
print(first(pair))
print(first(explicit))
print(first_dynamic(dynamic))
print(choose(pair[1]))
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"7\nyes\n42\n" + "Ї\n".encode() + b"9\n18\n6\nhi\n19\n20\n23\n25\n27\n24\n")
    expect_error("fn bad<A, B, A>(a: A): A { return a }", "E_GENERIC")
    expect_error("fn f<A,B,C>(a:A,b:B,c:C):C { return c }\nprint(f<i32,i32>(1,2,3))", "E_GENERIC")
    expect_error("let value: Result<i32,text,bool> = none", "E_GENERIC")

@test
def rc2_structural_generic_inference():
    sample = Scratch("""
struct Box<T> { value: T }
struct Pair<A, B> { first: A
    second: B }
fn unbox<T>(box: Box<T>): T { return box.value }
fn right<A, B>(pair: Pair<A, B>): B { return pair.second }
fn nested<A, B>(box: Box<Pair<A, B>>): B { return box.value.second }
fn identity<T>(value: T): T { return value }
fn fourth<A,B,C,D>(a:A,b:B,c:C,d:D): D { return d }
let boxed: Box<u16> = Box<u16>(42)
print(unbox(boxed))
let inferred = Box<text>("yes")
print(unbox(inferred))
print(right(Pair<i32, text>(1, "right")))
let inside: Box<Pair<i32, text>> = Box<Pair<i32, text>>(Pair<i32, text>(1, "nested"))
print(nested(inside))
print(identity(fourth(1, 2, 3, 'Ї')))
print(identity(fourth<i32,i32,i32,u16>(1,2,3,24)))
print(identity(boxed.value))
print(identity(inside.value.second))
let copied = identity(inside)
print(copied.value.second)
let result = fourth<i32,i32,i32,u16>(1,2,3,28)
print(identity(result))
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"42\nyes\nright\nnested\n" + "Ї\n".encode() + b"24\n42\nnested\nnested\n28\n")
    expect_error("struct Box<T> { value: T }\nfn f<T>(a: Box<T>, b: Box<T>): T { return a.value }\nprint(f(Box<i32>(1), Box<text>(\"x\")))", "E_GENERIC")

@test
def rc2_native_layout_constants():
    sample = Scratch("""
@packed
struct Packet { tag: u8
    value: u32 }
const BYTES = native_size<Packet>()
const ALIGN = native_align<Packet>()
const LETTER = 'Ї'
print(BYTES)
print(ALIGN)
print(native_size<u32>())
print(LETTER)
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"5\n1\n4\n" + "Ї\n".encode())
    expect_error("const X = native_size<text>()", "E_FFI")
    expect_error("const X = native_size<u8>(1)", "E_CONST")

@test
def lumios_native_field_offsets():
    sample = Scratch("""
struct Inner { small: u8
    word: u32 }
struct Outer { tag: u8
    inner: Inner
    end: u16 }
@packed
@align(8)
struct Packed { tag: u8
    inner: Inner
    end: u16 }
struct Box<T> { tag: u8
    value: T }
fn field_offset<T>(): usize { return native_offset<T>(word) }
const INNER = native_offset<Inner>(word)
const OUTER = native_offset<Outer>(inner)
const PACKED = native_offset<Packed>(end)
const NESTED = native_offset<Outer>(inner.word)
fn nested_offset<T>(): usize { return native_offset<T>(inner.word) }
fn default_offset(value: usize = native_offset<Outer>(inner.word)): usize { return value }
fn default_size(value: usize = native_size<Inner>()): usize { return value }
extern "C" fn compare_offsets(inner: usize, outer: usize, packed: usize, nested: usize): i32
fn main(): i32 {
    if INNER != 4 or OUTER != 4 or PACKED != 9 { return 1 }
    if native_offset<Outer>(tag) != 0 or native_offset<Outer>(end) != 12 { return 2 }
    if native_offset<Packed>(inner) != 1 or native_size<Packed>() != 16 { return 3 }
    if field_offset<Inner>() != 4 or native_offset<Box<u64>>(value) != 8 { return 4 }
    if NESTED != 8 or native_offset<Packed>(inner.word) != 5 or nested_offset<Outer>() != 8 { return 5 }
    if default_offset() != 8 or default_offset(3) != 3 or default_size() != 8 { return 6 }
    return compare_offsets(INNER, OUTER, PACKED, NESTED)
}
""")
    sample.write("helper.c", """
#include <stddef.h>
#include <stdint.h>
typedef struct { uint8_t small; uint32_t word; } Inner;
typedef struct { uint8_t tag; Inner inner; uint16_t end; } Outer;
typedef struct __attribute__((packed, aligned(8))) {
    uint8_t tag; Inner inner; uint16_t end;
} Packed;
int32_t compare_offsets(size_t inner, size_t outer, size_t packed, size_t nested) {
    return inner != offsetof(Inner, word)
        || outer != offsetof(Outer, inner)
        || packed != offsetof(Packed, end)
        || nested != offsetof(Outer, inner.word);
}
""")
    linked = subprocess.run(["cc", "-c", "helper.c", "-o", "helper.o"], cwd=sample.path, capture_output=True)
    assert linked.returncode == 0, linked.stderr
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, ["--link", "helper.o", *opts]), 0, b"")
    for target in ["x86_64-pc-windows-gnu", "aarch64-unknown-linux-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", "cross.o", "--target", target])
        assert result.returncode == 0, diagnostics(result)
    expect_error("struct A { x: u8 }\nprint(native_offset<A>(missing))", "E225")
    expect_error("print(native_offset<u32>(x))", "E_FFI")
    expect_error("struct A { x: text }\nprint(native_offset<A>(x))", "E_FFI")
    expect_error("struct A { x: u8 }\nprint(native_offset<A>(1))", "E224")
    expect_error("struct A { x: u8 }\nprint(native_offset<A>())", "E224")
    expect_error("struct A { x: u8 }\nprint(native_offset<A>(x: 0))", "E224")
    expect_error("struct A { x: u8 }\nprint(native_offset<A>(x.bad))", "E_FFI")
    expect_error("struct A { x: u8 }\nprint(native_offset<A>(x + 1))", "E224")
    alias = Scratch("""
use project.records
type Alias = records.Record
const OFFSET = native_offset<Alias>(visible)
print(OFFSET)
""")
    alias.write("records.tk", "public struct Record { hidden: u8\npublic visible: u32 }")
    assert_run(alias.build_binary("probe", []), 0, b"4\n")
    private = Scratch("""
use project.records
type Alias = records.Record
print(native_offset<Alias>(hidden))
""")
    private.write("records.tk", "public struct Record { hidden: u8\npublic visible: u32 }")
    result = private.run_tick(["check", "main.tk"])
    assert result.returncode != 0 and "E_MODULE_PRIVATE" in diagnostics(result), diagnostics(result)
    nested_private = Scratch("""
use project.records
type Alias = records.Outer
print(native_offset<Alias>(inner.hidden))
""")
    nested_private.write("records.tk", "public struct Inner { hidden: u8 }\npublic struct Outer { public inner: Inner }")
    result = nested_private.run_tick(["check", "main.tk"])
    assert result.returncode != 0 and "E_MODULE_PRIVATE" in diagnostics(result), diagnostics(result)


@test
def rc2_borrowed_callable_values():
    sample = Scratch("""
fn update(a: ref mut i32[2], b: ref i32[2]) {
    a[1] = b[0]
}
fn apply(op: fn(ref mut i32[2], ref i32[2]), a: ref mut i32[2], b: ref i32[2]) {
    op(a, b)
}
fn read(v: i32[...]): i32 { return v[0] }
fn main() {
    mut a = [1, 2]
    let b = [42, 3]
    let op: fn(ref mut i32[2], ref i32[2]) = update
    apply(op, a, b)
    print(a[1])
    let v = a[1..2]
    let reader: fn(i32[...]): i32 = read
    print(reader(v))
}
""")
    for name, opts in [("debug", []), ("release", ["--release"])]:
        assert_run(sample.build_binary(name, opts), 0, b"42\n42\n")
    expect_error("fn f(a: ref mut i32[2], b: ref i32[2]) { a[0] = b[0] }\nmut a = [1,2]\nlet op = f\nop(a,a)", "E223")
    expect_error("fn f(a: ref mut i32[2]) { a[0] = 3 }\nlet a = [1,2]\nlet op = f\nop(a)", "E210")

@test
def rc2_optional_generic_inference():
    sample = Scratch("""
fn value_or<T>(value: T?, fallback: T): T { return value else fallback }
fn present<T>(value: T?): bool { return value != none }
fn identity<T>(value: T): T { return value }
let a: u16? = some(15)
let b: text? = none
print(value_or(a, 3))
print(value_or(b, "empty"))
print(value_or(some(14), 4))
print(present(a))
print(present(some("hi")))
print(none == b)
print(a == none)
let items: u16[2] = [9, 10]
for item in items { print(identity(item)) }
for i in 1..3 { print(identity(i)) }
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"15\nempty\n14\ntrue\ntrue\ntrue\nfalse\n9\n10\n1\n2\n")

@test
def rc2_cross_target_native_symbols():
    sample = Scratch("""
@no_mangle
fn tick_marker(): usize { return native_size<usize>() }
fn main() { print(tick_marker()) }
""")
    for index, target in enumerate(["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu", "x86_64-pc-windows-gnu"]):
        path = f"target-{index}.o"
        result = sample.run_tick(["emit-object", "main.tk", path, "--target", target])
        assert result.returncode == 0, diagnostics(result)
        result = subprocess.run(["nm", str(sample.path / path)], capture_output=True)
        assert result.returncode == 0 and b" T tick_marker" in result.stdout, result.stderr + result.stdout

@test
def rc2_explicit_character_conversion():
    sample = Scratch("""
fn scalar(value: u32[0..=127]): char { return char(value) }
print(char(65))
print(u32('Ї'))
print(scalar(66))
print(checked_cast<u8>('A') else 0)
print(checked_cast<u8>('Ї') else 0)
fn decode(n: u32): char { return checked_cast<char>(n) else '?' }
print(decode(65))
print(decode(55296))
print(decode(57343))
print(decode(57344))
print(decode(1114112))
print(checked_cast<char>(-1) else '?')
""")
    assert_run(sample.build_binary("probe", ["--release"]), 0, b"A\n1031\nB\n65\n0\nA\n?\n?\n" + "\n".encode() + b"?\n?\n")
    expect_error("print(char(55296))", "E_CHAR")
    expect_error("fn invalid(value: u32): char { return char(value) }", "E_CHAR")

@test
def rc2_cross_target_scalar_array():
    sample = Scratch("""
fn main(): i32 {
    mut a: i32[] = []
    if not a.insert(0, 10) { return 1 }
    if not a.insert(0, 5) { return 2 }
    if not a.insert(2, 20) { return 3 }
    if a.insert(5, 9) { return 4 }
    if (a.remove(1) else 0) != 10 { return 5 }
    if a.remove(8) != none { return 6 }
    if (a.remove(0) else 0) != 5 { return 7 }
    if (a.remove(0) else 0) != 20 { return 8 }
    if a.remove(0) != none { return 9 }
    mut b: u8[] = []
    if not b.insert(0, 65) { return 10 }
    if not b.insert(0, 66) { return 11 }
    if (b.remove(1) else 0) != 65 { return 12 }
    if (b.remove(0) else 0) != 66 { return 13 }
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"")
    for target in ['aarch64-unknown-linux-gnu', 'i686-unknown-linux-gnu', 'i686-pc-windows-gnu']:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_managed_array():
    sample = Scratch("""
struct Entry {
    id: i32
    name: text
}
fn main(): i32 {
    mut a: text[] = []
    let name = "first"
    if not a.insert(0, "{name}") { return 1 }
    if not a.insert(0, "second") { return 2 }
    if a.insert(3, "invalid") { return 3 }
    let first = a.remove(1) else "?"
    if text_len(first) != 5 { return 4 }
    let second = a.pop() else "?"
    if text_len(second) != 6 { return 5 }
    if a.pop() != none { return 6 }
    mut items: Entry[] = []
    if not items.insert(0, Entry(1, "x")) { return 7 }
    let item = items.remove(0) else Entry(0, "?")
    if item.id != 1 { return 8 }
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"")
    for target in ['aarch64-unknown-linux-gnu', 'i686-unknown-linux-gnu', 'i686-pc-windows-gnu']:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_record_receiver():
    sample = Scratch("""
struct Point {
    x: i32
    label: text
    fn name(ref self): text { return self.label }
    fn set(ref mut self, v: i32) { self.x = v }
    fn again(ref mut self) { self.set(9) }
}
struct Tiny {
    n: i32
    fn set(ref mut self, v: i32) { self.n = v }
}
fn main(): i32 {
    mut p = Point(1, "one")
    p.set(2)
    p.again()
    if p.x != 9 { return 1 }
    if text_len(p.name()) != 3 { return 2 }
    mut t = Tiny(1)
    t.set(5)
    if t.n != 5 { return 3 }
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"")
    for target in ['aarch64-unknown-linux-gnu', 'i686-unknown-linux-gnu', 'i686-pc-windows-gnu']:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_callable():
    sample = Scratch("""
struct Triple {
    a: i32
    b: i32
    c: i32
}
fn plus(a: i32, b: i32): i32 { return checked_add(a, b) else 0 }
fn apply(op: fn(i32, i32): i32, a: i32, b: i32): i32 { return op(a, b) }
fn make(a: i32): Triple { return Triple(a, 2, 3) }
fn read(items: ref i32[2]): i32 { return items[1] }
fn main(): i32 {
    let op: fn(i32, i32): i32 = plus
    if op(1, 2) != 3 { return 1 }
    if apply(op, 2, 4) != 6 { return 2 }
    let make_fn: fn(i32): Triple = make
    let result = make_fn(12)
    if result.a != 12 { return 3 }
    let read_fn: fn(ref i32[2]): i32 = read
    let values: i32[2] = [10, 42]
    if read_fn(values) != 42 { return 4 }
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"")
    for target in ['aarch64-unknown-linux-gnu', 'i686-unknown-linux-gnu', 'i686-pc-windows-gnu']:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_managed_pack():
    sample = Scratch("""
struct Item {
    id: i32
    name: text
}
fn choose(values: text...): text { return values.get(0) else "empty" }
fn first(values: Item...): Item { return values.get(0) else Item(0, "") }
fn main(): i32 {
    let first_text = "hello"
    let name = choose("{first_text}", "world")
    if text_len(name) != 5 { return 1 }
    let empty = choose()
    if text_len(empty) != 5 { return 2 }
    let item = first(Item(1, "a"), Item(2, "b"))
    if item.id != 1 { return 3 }
    if text_len(item.name) != 1 { return 4 }
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"")
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_owned_interpolation():
    sample = Scratch("""
fn main(): i32 {
    let title = "Tick"
    let num: i32 = 42
    let sign = true
    let letter = 'Ї'
    let value = "{title}: {num} {sign} {letter}"
    if text_len(value) != 16 { return 1 }
    let again = "{value}!"
    if text_len(again) != 17 { return 2 }
    print(again)
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, "Tick: 42 true Ї!\n".encode())
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_utf8_args():
    sample = Scratch("""
fn make(byte: u8): text? {
    mut bytes: u8[] = []
    if not bytes.push(195) or not bytes.push(byte) { return none }
    return text_from_utf8(bytes)
}
fn main(): i32 {
    let good = make(169) else ""
    if text_len(good) != 2 { return 1 }
    if make(0) != none { return 2 }
    if arg_count() != 1 { return 3 }
    let arg = arg_at(0) else ""
    if text_len(arg) != 2 { return 4 }
    print(arg)
    return 0
}
""")
    binary = sample.build_binary("native", ["--release"])
    result = subprocess.run([str(binary), "é"], capture_output=True)
    assert result.returncode == 0 and result.stdout == "é\n".encode(), result
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_cross_target_scalar_c_abi():
    sample = Scratch("""
extern "C" fn abs(x: i32): i32
export "C" fn echo_c(x: i16): i16 { return x }
fn main(): i32 {
    let p: extern fn(i16): i16 = echo_c
    if p(-7) != -7 { return 1 }
    if abs(-42) != 42 { return 2 }
    return 0
}
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"")
    sample.write("library.tk", 'export "C" fn echo_c(x: i16): i16 { return x }')
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)
        result = sample.run_tick(["emit-library-object", "library.tk", target + "-lib.o", "--target", target])
        assert result.returncode == 0, diagnostics(result)
        result = subprocess.run(["nm", str(sample.path / (target + "-lib.o"))], capture_output=True)
        name = b" T _echo_c" if "windows" in target else b" T echo_c"
        assert result.returncode == 0 and name in result.stdout, result.stdout + result.stderr
        assert b" T main" not in result.stdout and b" T _main" not in result.stdout

@test
def rc2_nested_generic_result_evidence():
    sample = Scratch("""
use project.api
struct Box<T> { value: T }
fn box<T>(v: T): Box<T> { return Box<T>(v) }
fn unbox<T>(v: Box<T>): T { return v.value }
fn identity<T>(v: T): T { return v }
fn main() {
    print(unbox(box(42)))
    print(unbox(Box("inferred")))
    print(identity(unbox(box("nested"))))
    print(identity(api.number()))
    print(identity(api.echo(42)))
    print(identity(api.echo<u16>(7)))
    print(identity(api.echo(api.echo(9))))
}
""")
    sample.write("api.tk", """
public fn number(): i32 { return 12 }
public fn echo<T>(v: T): T { return v }
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"42\ninferred\nnested\n12\n42\n7\n9\n")

@test
def rc2_cross_target_float_c_abi():
    sample = Scratch("""
extern "C" fn fabsf(x: f32): f32
export "C" fn f32_echo(x: f32): f32 { return x }
fn main(): i32 {
    let ptr: extern fn(f32): f32 = f32_echo
    let val: f32 = -2.0
    if f32_echo(val) != val { return 1 }
    if ptr(fabsf(val)) != 2.0 { return 2 }
    return 0
}
""")
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_qualified_generic_result_identity():
    sample = Scratch("""
use project.api
struct Box { public value: i32 }
fn id<T>(v: T): T { return v }
fn main() {
    print(id(api.make(7)).value)
    print(api.echo(Box(8)).value)
    print(api.echo<Box>(Box(9)).value)
    let d = api.box(10)
    print(id(d).value)
    print(id(api.Box<i32>(11)).value)
    print(id(api.box(12).value))
    let v: api.Box<i32> = api.box(13)
    print(id(v).value)
    print(id(api.echo<Box>(Box(14))).value)
}
""")
    sample.write("api.tk", """
public struct Remote { public value: i32 }
public struct Box<T> { public value: T }
public fn make(v: i32): Remote { return Remote(v) }
public fn echo<T>(v: T): T { return v }
public fn box<T>(v: T): Box<T> { return Box<T>(v) }
""")
    assert_run(sample.build_binary("native", ["--release"]), 0, b"7\n8\n9\n10\n11\n12\n13\n14\n")


@test
def rc2_canonical_elif():
    sample = Scratch("""
fn main() {
    if false { print(1) }
    elif true { print(2) }
    else { print(3) }
    let n = if false { 4 } elif true { 5 } else { 6 }
    print(n)
}
""")
    assert_run(sample.build_binary("native"), 0, b"2\n5\n")
    alternative = Scratch("""
fn main() {
    if false { print(1) }
    else if true { print(2) }
    else { print(3) }
    let n = if false { 4 } else if true { 5 } else { 6 }
    print(n)
}
""")
    assert_run(alternative.build_binary("native"), 0, b"2\n5\n")


@test
def rc2_cross_target_aggregate_c_abi():
    sample = Scratch((ROOT / "bootstrap/aggregate_abi_conformance.tk").read_text())
    result = sample.run_tick(["emit-object", "main.tk", "arm.o", "--target", "aarch64-unknown-linux-gnu"])
    assert result.returncode == 0, diagnostics(result)
    sample.write("main.tk", """
struct Tiny { public a: i8
    public b: u16 }
struct Wide { public x: i32
    public y: i32
    public z: i32 }
extern "C" fn c_tiny(x: Tiny): Tiny
extern "C" fn c_wide(x: Wide): Wide
export "C" fn tick_tiny(x: Tiny): Tiny { return x }
export "C" fn tick_wide(x: Wide): Wide { return x }
fn main(): i32 {
    let x = c_tiny(Tiny(-3, 100))
    if x.a != -3 { return 1 }
    let y = c_wide(Wide(1, 2, 3))
    if y.z != 3 { return 2 }
    let p: extern fn(Wide): Wide = tick_wide
    if p(y).y != 2 { return 3 }
    if tick_tiny(x).b != 100 { return 4 }
    return 0
}
""")
    for target in ["i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc2_transitive_generic_result_identity():
    sample = Scratch("""
use project.api
fn id<T>(v: T): T { return v }
fn main() {
    print(id(api.make(17)).value)
    print(id(api.make_generic(18)).value)
}
""")
    sample.write("api.tk", """
use project.data
public fn make(v: i32): data.Remote { return data.Remote(v) }
public fn make_generic<T>(v: T): data.Box<T> { return data.Box<T>(v) }
""")
    sample.write("data.tk", """
public struct Remote { public value: i32 }
public struct Box<T> { public value: T }
""")
    assert_run(sample.build_binary("native"), 0, b"17\n18\n")


@test
def rc2_typed_units():
    source = """
@unit struct Seconds { public value: f32 }
@unit struct Meters { public value: f32 }
@unit struct Bytes { public value: u32 }
fn id<T>(v: T): T { return v }
fn main() {
    let mut elapsed = Seconds(1.25)
    elapsed += Seconds(2.5)
    print(elapsed.value)
    print((elapsed - Seconds(0.75)).value)
    print(elapsed > Seconds(1.0))
    print(Bytes(4) == Bytes(4))
    print((elapsed * 2.0).value)
    print((2.0 * elapsed).value)
    print((elapsed / 2.0).value)
    print(elapsed / Seconds(1.25))
    elapsed *= 2.0
    elapsed /= 2.0
    print(id(elapsed).value)
    print((Bytes(1) + Bytes(2)).value)
}
"""
    sample = Scratch(source)
    expected = b"3.75\n3\ntrue\ntrue\n7.5\n7.5\n1.875\n3\n3.75\n3\n"
    for release in [False, True]:
        assert_run(sample.build_binary("units" + str(release), ["--release"] if release else []), 0, expected)
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)
    for expression in ["Seconds(1.0) + Meters(1.0)", "Seconds(1.0) * Seconds(2.0)",
                       "Seconds(1.0) + 1.0", "1.0 / Seconds(1.0)"]:
        expect_error("@unit struct Seconds { public value: f32 }\n"
                     "@unit struct Meters { public value: f32 }\nfn main() { let x = "
                     + expression + "\n}", "E_UNIT")
    expect_error("@unit struct Bad { public value: text }\nfn main() {}", "E_UNIT")
    expect_error("@unit struct Bad { value: f32 }\nfn main() {}", "E_UNIT")
    expect_error("@unit struct Bytes { public value: u8 }\nfn main() { let b = Bytes(255) + Bytes(1)\n}", "E305")
    expect_error('@unit struct Seconds { public value: f32 }\nextern "C" fn bad(x: Seconds)\nfn main() {}', "E_FFI")

@test
def rc3_system_library_conformance():
    for module in ["system_bits", "binary_wide", "formulas", "device"]:
        source = (ROOT / "bootstrap" / ("stdlib_" + module + "_conformance.tk")).read_text()
        sample = Scratch(source)
        assert_run(sample.build_binary(module, ["--release"]), 0, b"")
        targets = []
        if module == "system_bits":
            targets = ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu", "i686-pc-windows-gnu", "x86_64-pc-windows-gnu"]
        elif module == "binary_wide":
            targets = ["aarch64-unknown-linux-gnu", "x86_64-pc-windows-gnu"]
        for target in targets:
            result = sample.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
            assert result.returncode == 0, diagnostics(result)

@test
def rc3_legacy_spelling_rejected():
    for source in [
        "pub fn f() {}", "use module(math)", "print(true && false)",
        "print(true || false)", "print(!false)", "loop { break }",
        "fn f(): i32 = 1", "extern fn foo(): i32",
        "use std.math\nprint(math::pi())",
    ]:
        expect_error(source)
    assert_run(Scratch("let mut x = 1\nx = 2\nprint(x)").build_binary("mutable"), 0, b"2\n")

@test
def rc3_graphics_and_glide():
    for name, output, expected, image_size in [
        ("tlgp", "tlgp.ppm", b"", (16, 12)),
        ("glide", "gld.ppm", b"increment\n", (160, 100)),
    ]:
        project = Scratch((ROOT / "bootstrap" / f"stdlib_{name}_conformance.tk").read_text())
        exe = project.build_binary(name, ("--release",))
        result = subprocess.run([str(exe)], cwd=project.path, capture_output=True, timeout=30)
        assert result.returncode == 0 and result.stdout == expected, (result.returncode, result.stdout, result.stderr)
        w, h = image_size
        header = f"P6\n{w} {h}\n255\n".encode()
        pixels = (project.path / output).read_bytes()
        assert pixels.startswith(header) and len(pixels) == len(header) + w*h*3
        assert len(set(pixels[len(header):])) > 2


@test
def rc3_private_sdk_intrinsics():
    expect_error("fn main() { print(__tick_process_id()) }", "E218", "private SDK intrinsic")
    expect_error("fn main() { let mut b = zero_bytes(32)\n let _ = __tick_random(b) }", "E218")
    project = Scratch("use std.sys\nfn main() { print(sys.os()) }")
    assert_run(project.build_binary("sys"), 0, b"linux\n")

@test
def rc3_file_binary_regions():
    project = Scratch((ROOT / "bootstrap" / "stdlib_file_binary_conformance.tk").read_text())
    exe = project.build_binary("binary-regions", ("--release",))
    result = subprocess.run([str(exe)], cwd=project.path, capture_output=True, timeout=30)
    assert result.returncode == 0, (result.returncode, result.stdout, result.stderr)

@test
def rc3_tlgp_portable_core():
    project = Scratch((ROOT / "bootstrap" / "stdlib_tlgp_core_conformance.tk").read_text())
    assert_run(project.build_binary("tlgp-core", ("--release",)), 0, b"")
    for target in ["aarch64-unknown-linux-gnu", "i686-unknown-linux-gnu",
                   "i686-pc-windows-gnu", "x86_64-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target+".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)

@test
def rc4_fixed_byte_c_abi():
    project = Scratch((ROOT / "bootstrap/ffi_buffers_conformance.tk").read_text())
    obj = project.path / "fixture.o"
    subprocess.run(["cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror",
                    "-c", str(ROOT / "bootstrap/ffi_buffers_conformance.c"), "-o", str(obj)], check=True)
    for release in [False, True]:
        opts = ["--link", str(obj)] + (["--release"] if release else [])
        assert_run(project.build_binary("ffi-buffers-" + str(release), opts), 0, b"")
    result = project.run_tick(["emit-object", "main.tk", "win.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)
    for source, code in [
        ('extern "C" fn use_buf(b: ref mut u8[8])\nfn main() { let b = zero_bytes(8)\nuse_buf(b) }', "E210"),
        ('extern "C" fn use_buf(b: ref u8[8])\nfn main() { let b = zero_bytes(4)\nuse_buf(b) }', "E223"),
        ('extern "C" fn pair(a: ref mut u8[8], b: ref u8[8])\nfn main() { let mut b = zero_bytes(8)\npair(b,b) }', "E223"),
        ('extern "C" fn bad(b: ref mut u8[])\nfn main() {}', "E_FFI"),
        ('extern "C" fn bad(): ref u8[8]\nfn main() {}', "E_BORROW"),
    ]:
        expect_error(source, code)

@test
def rc4_freestanding_and_foreign_guards():
    import signal
    import resource
    project = Scratch((ROOT / "examples/freestanding.tk").read_text())
    result = project.run_tick(["emit-library-object", "main.tk", "core.o"])
    assert result.returncode == 0, diagnostics(result)
    obj = project.path / "core.o"
    assert subprocess.check_output(["nm", "-u", str(obj)]) == b""
    entry = project.path / "entry.o"
    subprocess.run(["cc", "-c", str(ROOT / "bootstrap/freestanding_start.S"), "-o", str(entry)], check=True)
    exe = project.path / "freestanding"
    subprocess.run(["ld", "-o", str(exe), str(entry), str(obj)], check=True)
    assert b"INTERP" not in subprocess.check_output(["readelf", "-l", str(exe)])
    assert_run(exe, 0, b"")
    guard = project.path / "guard"
    subprocess.run(["cc", "-O2", str(ROOT / "bootstrap/ffi_buffer_guard.c"), str(obj), "-o", str(guard)], check=True)
    assert subprocess.run([str(guard), "valid"], timeout=10).returncode == 0
    # Do not leave expected trap core dumps on the machine.
    def no_core():
        resource.setrlimit(resource.RLIMIT_CORE, (0,0))
    for case in ["null", "wrap", "overlap", "reverse"]:
        result = subprocess.run([str(guard), case], timeout=10, preexec_fn=no_core)
        assert result.returncode == -signal.SIGILL, (case, result.returncode)

@test
def rc4_trusted_raw_memory():
    project = Scratch((ROOT / "bootstrap/raw_memory_conformance.tk").read_text())
    bridge = project.path / "raw.o"
    fixture = project.path / "fixture.o"
    subprocess.run(["cc", "-c", str(ROOT / "native/system/x86_64_raw.S"),
                    "-o", str(bridge)], check=True)
    subprocess.run(["cc", "-std=c11", "-Wall", "-Werror", "-Wextra", "-c",
                    str(ROOT / "bootstrap/raw_memory_conformance.c"), "-o", str(fixture)], check=True)
    assert subprocess.check_output(["nm", "-u", str(bridge)]) == b""
    # Exercise the Microsoft x64 register ABI on the Linux test host.
    # This does not substitute for a Windows runtime or COFF link test.
    ms_bridge = project.path / "raw-ms.o"
    ms_exe = project.path / "raw-msabi"
    subprocess.run(["cc", "-D_WIN32", "-c", str(ROOT / "native/system/x86_64_raw.S"),
                    "-o", str(ms_bridge)], check=True)
    subprocess.run(["cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror",
                    str(ROOT / "bootstrap/raw_memory_msabi.c"), str(ms_bridge),
                    "-o", str(ms_exe)], check=True)
    assert_run(ms_exe, 0, b"")
    for release in (False, True):
        flags = ["--link", str(bridge), "--link", str(fixture)] + (["--release"] if release else [])
        assert_run(project.build_binary("raw-" + str(release), flags), 0, b"")
    project.write("main.tk", (ROOT / "examples/raw_freestanding.tk").read_text())
    win = project.run_tick(["emit-library-object", "main.tk", "raw-win64.o",
                            "--target", "x86_64-pc-windows-gnu"])
    assert win.returncode == 0, diagnostics(win)
    assert (project.path / "raw-win64.o").read_bytes()[:2] == b"\x64\x86"
    result = project.run_tick(["emit-library-object", "main.tk", "raw-core.o"])
    assert result.returncode == 0, diagnostics(result)
    entry = project.path / "raw-start.o"
    subprocess.run(["cc", "-c", str(ROOT / "bootstrap/raw_freestanding_start.S"),
                    "-o", str(entry)], check=True)
    exe = project.path / "raw-freestanding"
    subprocess.run(["ld", "-o", str(exe), str(entry),
                    str(project.path / "raw-core.o"), str(bridge)], check=True)
    assert subprocess.check_output(["nm", "-u", str(exe)]) == b""
    assert b"INTERP" not in subprocess.check_output(["readelf", "-l", str(exe)])
    assert_run(exe, 0, b"")

@test
def rc4_scope_resource_cleanup():
    project = Scratch((ROOT / "bootstrap/resource_scope_conformance.tk").read_text())
    for release in (False, True):
        exe = project.build_binary("resource-" + str(release), ["--release"] if release else [])
        result = subprocess.run([str(exe)], cwd=project.path, capture_output=True, timeout=30)
        assert result.returncode == 0 and not (project.path / "resource-scope.tmp").exists(), result

@test
def rc4_scoped_socket_cleanup():
    project = Scratch((ROOT / "bootstrap/stdlib_scoped_network_conformance.tk").read_text())
    for release in (False, True):
        exe = project.build_binary("scoped-net-" + str(release), ["--release"] if release else [])
        assert_run(exe, 0, b"")
    for source, code in [
        ('fn main() { let slot: usize[2] = [0,0]\nlet copy = slot }', "E223"),
        ('use std.net.scoped as sockets\nfn main() { let mut slot: usize[2] = [0,0]\nlet _ = sockets.tcp_accept(slot,slot) else error cause { return } }', "E223"),
    ]:
        expect_error(source, code)

@test
def rc4_scoped_virtual_memory():
    project = Scratch((ROOT / "bootstrap/stdlib_mapping_conformance.tk").read_text())
    bridge = project.path / "raw.o"
    mapping = project.path / "mapping.o"
    for name, output in [("x86_64_raw.S", bridge), ("x86_64_mapping.S", mapping)]:
        subprocess.run(["cc", "-c", str(ROOT / "native/system" / name), "-o", str(output)], check=True)
        assert subprocess.check_output(["nm", "-u", str(output)]) == b""
    for release in (False, True):
        flags = ["--link", str(bridge), "--link", str(mapping)] + (["--release"] if release else [])
        assert_run(project.build_binary("mapping-" + str(release), flags), 0, b"")
    win = project.run_tick(["emit-object", "main.tk", "mapping-win.o", "--target", "x86_64-pc-windows-gnu"])
    assert win.returncode == 0, diagnostics(win)
    assert (project.path / "mapping-win.o").read_bytes()[:2] == b"\x64\x86"
    ms = project.path / "mapping-ms.o"
    exe = project.path / "mapping-ms"
    subprocess.run(["cc", "-D_WIN32", "-c", str(ROOT / "native/system/x86_64_mapping.S"), "-o", str(ms)], check=True)
    subprocess.run(["cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror",
                    str(ROOT / "bootstrap/mapping_msabi.c"), str(ms), "-o", str(exe)], check=True)
    assert_run(exe, 0, b"")
    expect_error("use std.mem.mapping\nfn main() { let slot: usize[2] = [0,0]\nlet _ = mapping.atomic_or32(slot,0,1) }", "E210")

@test
def rc4_kernel_primitives():
    project = Scratch((ROOT / "bootstrap/kernel_primitives_conformance.tk").read_text())
    obj = project.path / "kernel.o"
    subprocess.run(["cc", "-c", str(ROOT / "native/system/x86_64_kernel.S"), "-o", str(obj)], check=True)
    assert subprocess.check_output(["nm", "-u", str(obj)]) == b""
    assembly = subprocess.check_output(["objdump", "-d", str(obj)]).decode()
    for instruction in ("cli", "sti", "invlpg", "%cr2", "out", "pause", "pushf"):
        assert instruction in assembly
    for release in (False, True):
        flags = ["--link", str(obj)] + (["--release"] if release else [])
        assert_run(project.build_binary("kernel-safe-" + str(release), flags), 0, b"")

@test
def lumios_native_cpu():
    project = Scratch((ROOT / "bootstrap/stdlib_cpu_native_conformance.tk").read_text())
    bridge = project.path / "cpu.o"
    fixture = project.path / "fixture.o"
    subprocess.run(["cc", "-c", str(ROOT / "native/system/x86_64_cpu.S"), "-o", str(bridge)], check=True)
    subprocess.run(["cc", "-std=c11", "-Wall", "-Wextra", "-Werror", "-c", str(ROOT / "bootstrap/cpu_native_conformance.c"), "-o", str(fixture)], check=True)
    assert subprocess.check_output(["nm", "-u", str(bridge)]) == b""
    for release in (False, True):
        opts = ["--link", str(bridge), "--link", str(fixture)] + (["--release"] if release else [])
        assert_run(project.build_binary("cpu-" + str(release), opts), 0, b"")
    result = project.run_tick(["emit-object", "main.tk", "cpu-win64.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)
    assert (project.path / "cpu-win64.o").read_bytes()[:2] == b"\x64\x86"
    ms_bridge = project.path / "cpu-ms.o"
    ms_exe = project.path / "cpu-ms"
    subprocess.run(["cc", "-D_WIN32", "-c", str(ROOT / "native/system/x86_64_cpu.S"), "-o", str(ms_bridge)], check=True)
    subprocess.run(["cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", str(ROOT / "bootstrap/cpu_native_msabi.c"), str(ms_bridge), "-o", str(ms_exe)], check=True)
    assert_run(ms_exe, 0, b"")


@test
def lumios_kernel_object_gate():
    checker = ROOT / "bootstrap/verify_kernel_object.py"
    import sys
    valid = Scratch((ROOT / "examples/freestanding.tk").read_text())
    result = valid.run_tick(["emit-library-object", "main.tk", "core.o",
                            "--target", "x86_64-unknown-linux-gnu"])
    assert result.returncode == 0, diagnostics(result)
    def audit(path, success, reason="", args=()):
        result = subprocess.run([sys.executable, str(checker), str(path), *args], capture_output=True)
        message = diagnostics(result)
        assert (result.returncode == 0) == success and reason in message, message
    audit(valid.path / "core.o", True, "kernel object preflight passed")
    audit(valid.path / "core.o", False, "combined call stack exceeds", ["--max-stack", "200"])
    # Some GNU assemblers add this note automatically; accept only baseline
    # usage metadata, not executable data or stronger ISA requirements.
    for bits, success in [(1, True), (2, False)]:
        note = Scratch()
        note.write("probe.S", ".text\n.globl probe\n.type probe,@function\nprobe:\n"
                   "pushq %rbp\nmovq %rsp,%rbp\nsubq $0,%rsp\nmovl $0,%eax\nleave\nret\n"
                   ".size probe,.-probe\n.section .note.GNU-stack,\"\",@progbits\n"
                   ".section .note.gnu.property,\"a\",@note\n.p2align 3\n"
                   ".long 4,16,5\n.asciz \"GNU\"\n"
                   f".long 0xc0010002,4,{bits},0\n")
        subprocess.run(["cc", "-c", "probe.S", "-o", "probe.o"], cwd=note.path, check=True)
        audit(note.path / "probe.o", success, "kernel object preflight passed" if success else "unexpected allocatable section")

    result = valid.run_tick(["emit-library-object", "main.tk", "win.o",
                            "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)
    audit(valid.path / "win.o", False, "expected little-endian AMD64")
    for source, reason in [
        ('export "C" fn value(x: f64): f64 { return x + 1.0 }', "non-integer instruction"),
        ('extern "C" fn host_service(): i32\nexport "C" fn value(): i32 { return host_service() }', "undefined symbol"),
        ('export "C" fn value(n: u32): u32 { if n == 0 { return 0 }\nreturn value(n - 1) }', "recursive call"),
    ]:
        bad = Scratch(source)
        result = bad.run_tick(["emit-library-object", "main.tk", "bad.o",
                              "--target", "x86_64-unknown-linux-gnu"])
        assert result.returncode == 0, diagnostics(result)
        audit(bad.path / "bad.o", False, reason)
    for code, reason in [
        ("syscall", "non-integer instruction"),
        ("movq %rax,-8(%rsp)", "red-zone or unmodeled stack access"),
        ("call *%rax", "indirect control transfer"),
    ]:
        bad = Scratch()
        bad.write("bad.S", ".text\n.globl probe\n.type probe,@function\nprobe:\n"
                  "pushq %rbp\nmovq %rsp,%rbp\nsubq $0,%rsp\n" + code +
                  "\nleave\nret\n.size probe,.-probe\n.section .note.GNU-stack,\"\",@progbits\n")
        subprocess.run(["cc", "-c", "bad.S", "-o", "bad.o"], cwd=bad.path, check=True)
        audit(bad.path / "bad.o", False, reason)
    bad = Scratch()
    bad.write("bad.S", ".text\n.globl probe\n.type probe,@function\nprobe:\n"
              "pushq %rbp\nmovq %rsp,%rbp\nsubq $2048,%rsp\nleave\nret\n"
              ".size probe,.-probe\n.section .note.GNU-stack,\"\",@progbits\n")
    subprocess.run(["cc", "-c", "bad.S", "-o", "bad.o"], cwd=bad.path, check=True)
    audit(bad.path / "bad.o", False, "frame exceeds")


@test
def stable_automatic_stream_ownership():
    project = Scratch((ROOT / "bootstrap/stream_ownership_conformance.tk").read_text())
    fixture = project.path / "stream.o"
    subprocess.run(["cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-c",
                    str(ROOT / "bootstrap/stream_ownership_conformance.c"), "-o", str(fixture)], check=True)
    for release in (False, True):
        flags = ["--link", str(fixture)] + (["--release"] if release else [])
        exe = project.build_binary("stream-owner-" + str(release), flags)
        result = subprocess.run([str(exe)], cwd=project.path, capture_output=True, timeout=30)
        assert result.returncode == 0 and not (project.path / "ownership-test.tmp").exists(), result
    for expression in ("array_get(document,0)", "array_set(document,0,usize(1))", "document[0]"):
        expect_error('use std.file\nfn main() {\nlet mut document = file.open("file.txt") else error cause { return }\nlet value = ' + expression + '\n}', "E_BORROW")

@test
def stable_automatic_mapping_ownership():
    project = Scratch((ROOT / "bootstrap/mapping_ownership_conformance.tk").read_text())
    fixture = project.path / "mapping-owner.o"
    bridge = project.path / "raw.o"
    subprocess.run(["cc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-c",
                    str(ROOT / "bootstrap/mapping_ownership_conformance.c"), "-o", str(fixture)], check=True)
    subprocess.run(["cc", "-c", str(ROOT / "native/system/x86_64_raw.S"), "-o", str(bridge)], check=True)
    for release in (False, True):
        flags = ["--link", str(fixture), "--link", str(bridge)] + (["--release"] if release else [])
        assert_run(project.build_binary("mapping-owner-" + str(release), flags), 0, b"")
    win = project.run_tick(["emit-object", "main.tk", "mapping-owner-win.o", "--target", "x86_64-pc-windows-gnu"])
    assert win.returncode == 0, diagnostics(win)
    assert (project.path / "mapping-owner-win.o").read_bytes()[:2] == b"\x64\x86"
    base = 'use std.mem.mapping\nfn main() {\nlet area = mapping.open(4096) else error cause { return }\n'
    for expr in ("array_get(area,0)", "array_set(area,0,usize(1))", "area[0]", "steal(area)"):
        expect_error(base + "let value = " + expr + "\n}\nfn steal(slot: ref usize[2]): usize { return slot[0] }", "E_BORROW")
    expect_error(base + "let copy = area\n}", "E223")
    expect_error(base + "let changed = area.write32(0,42)\n}", "E210")
    expect_error('use std.file\nfn main() {\nlet mut document = file.open("file.txt") else error cause { return }\nlet value = steal(document)\n}\nfn steal(slot: ref usize[1]): usize { return slot[0] }', "E_BORROW")

@test
def stable_owned_stream_worker_move():
    project = Scratch((ROOT / "bootstrap/workers_conformance.tk").read_text())
    project.write("examples/hello.tk", (ROOT / "examples/hello.tk").read_text())
    for release in (False, True):
        exe = project.build_binary("owned-worker-" + str(release), ["--release"] if release else [])
        result = subprocess.run([str(exe)], cwd=project.path, capture_output=True, timeout=30)
        assert result.returncode == 0, result


@test
def lumios_kernel_module_metadata_gate():
    # These are synthetic ELF controls for the metadata checker only.
    # No kernel module is built by Kbuild or loaded by this unit test.
    import importlib.util
    spec = importlib.util.spec_from_file_location("kernel_gate", ROOT / "bootstrap/verify_kernel_module.py")
    gate = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gate)
    fixture = Scratch()
    source = '''
__attribute__((used, section(".modinfo"))) static const char vermagic[] = "vermagic=fixture-release SMP";
__attribute__((used, section(".modinfo"))) static const char license[] = "license=GPL";
int tick_packet_init(void) { return 0; }
int tick_checksum(void) { return 28; }
int init_module(void) { return 0; }
void cleanup_module(void) {}
'''
    for name, contents, expected, reason in [
        ("valid", source, "fixture-release", ""),
        ("wrong_release", source, "different-release", "vermagic"),
        ("missing_license", source.replace("license=GPL", "license=Other"), "fixture-release", "license"),
        ("license_prefix", source.replace("license=GPL", "license=GPL-Other"), "fixture-release", "license"),
        ("missing_symbol", source.replace("tick_checksum", "other_checksum"), "fixture-release", "missing linked"),
        ("no_metadata", "int tick_packet_init(void) { return 0; }", "fixture-release", "vermagic"),
    ]:
        fixture.write(name + ".c", contents)
        obj = fixture.path / (name + ".o")
        subprocess.run(["cc", "-c", name + ".c", "-o", str(obj)], cwd=fixture.path, check=True)
        try:
            gate.validate_linked_module(obj, expected)
        except ValueError as exc:
            assert reason and reason in str(exc), str(exc)
        else:
            assert not reason, name


@test
def release_corpus_checkout_identity():
    import importlib.util
    spec = importlib.util.spec_from_file_location("release_preflight", ROOT / "bootstrap/release_preflight.py")
    gate = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gate)
    fixture = Scratch()
    fixture.write("case.json", "{}")
    def git(*args):
        return subprocess.check_output(["git", "-C", str(fixture.path), *args], text=True).strip()
    git("init", "-q")
    git("add", "case.json")
    git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
        "commit", "-qm", "Fixture")
    revision = git("rev-parse", "HEAD")
    assert gate.pinned_checkout(fixture.path, revision)
    assert not gate.pinned_checkout(fixture.path, "0" * 40)
    fixture.write("case.json", "[]")
    assert not gate.pinned_checkout(fixture.path, revision)
    git("restore", "case.json")
    fixture.write("extra.json", "{}")
    assert not gate.pinned_checkout(fixture.path, revision)
    (fixture.path / "extra.json").unlink()
    (fixture.path / "nested").mkdir()
    assert not gate.pinned_checkout(fixture.path / "nested", revision)
    assert gate.pinned_checkout(fixture.path, revision)


@test
def ffi_typed_opaque_cptr():
    project = Scratch((ROOT / "bootstrap/ffi_cptr_conformance.tk").read_text())
    obj = project.path / "fixture.o"
    subprocess.run(["cc", "-std=c11", "-Wall", "-Wextra", "-Werror",
                    "-c", str(ROOT / "bootstrap/ffi_cptr_conformance.c"), "-o", str(obj)], check=True)
    for release in [False, True]:
        opts = ["--link", str(obj)] + (["--release"] if release else [])
        assert_run(project.build_binary("cptr-" + str(release), opts), 0, b"")
    result = project.run_tick(["emit-object", "main.tk", "win.o", "--target", "x86_64-pc-windows-gnu"])
    assert result.returncode == 0, diagnostics(result)
    prefix = ('struct A { marker: u8 }\nstruct B { marker: u8 }\n'
              'extern "C" fn get(): cptr<A>\nextern "C" fn use_b(p: cptr<B>)\n')
    for source, code in [
        ('fn main() { use_b(get()) }', "E215"),
        ('fn main() { let a = get()\n let b: cptr<B> = cptr_null()\n if a == b {} }', "E215"),
        ('fn main() { let a = get()\n let b = a + a }', "E216"),
        ('fn main() { let a = get()\n let b = usize(a) }', "E224"),
        ('fn main() { let a: cptr<A> = 1 }', "E215"),
        ('fn main() { let a = cptr_null() }', "E_FFI"),
        ('extern "C" fn bogus(): ref u8[8]\nfn main() {}', "E_BORROW"),
        ('extern "C" fn bogus(): ref cptr<A>\nfn main() {}', "E_BORROW"),
        ('extern "C" fn fill(p: ref mut cptr<A>[1])\nfn main() { let p: cptr<A> = cptr_null()\n let arr: cptr<A>[1] = [p]\n fill(arr) }', "E210"),
    ]:
        expect_error(prefix + source, code)


@test
def ffi_wayland_retained_callback():
    from harness import Skip
    project = Scratch((ROOT / "bootstrap/wayland_cptr_conformance.tk").read_text())
    from pathlib import Path
    lib = Path(subprocess.check_output(["cc", "-print-file-name=libwayland-server.so.0"], text=True).strip())
    if not lib.is_absolute() or not lib.is_file():
        raise Skip("libwayland-server.so.0 is not installed")
    for release in [False, True]:
        opts = ["--link", str(lib)] + (["--release"] if release else [])
        assert_run(project.build_binary("wayland-" + str(release), opts), 0, b"")
    # ABI code generation only; target-host execution requires the configured runner.
    for target in ["x86_64-pc-windows-gnu", "aarch64-unknown-linux-gnu",
                   "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)


@test
def ffi_c_bool_abi():
    project = Scratch((ROOT / "bootstrap/ffi_bool_conformance.tk").read_text())
    obj = project.path / "fixture.o"
    subprocess.run(["cc", "-std=c11", "-Wall", "-Wextra", "-Werror", "-c",
                    str(ROOT / "bootstrap/ffi_bool_conformance.c"), "-o", str(obj)], check=True)
    for release in [False, True]:
        opts = ["--link", str(obj)] + (["--release"] if release else [])
        assert_run(project.build_binary("bool-" + str(release), opts), 0, b"")
    for target in ["x86_64-pc-windows-gnu", "aarch64-unknown-linux-gnu",
                   "i686-unknown-linux-gnu", "i686-pc-windows-gnu"]:
        result = project.run_tick(["emit-object", "main.tk", target + ".o", "--target", target])
        assert result.returncode == 0, diagnostics(result)


@test
def ffi_wayland_native_listener():
    from harness import Skip
    from pathlib import Path
    project = Scratch((ROOT / "bootstrap/wayland_listener_conformance.tk").read_text())
    lib = Path(subprocess.check_output(["cc", "-print-file-name=libwayland-server.so.0"], text=True).strip())
    if not lib.is_absolute() or not lib.is_file():
        raise Skip("libwayland-server.so.0 is not installed")
    for release in [False, True]:
        opts = ["--link", str(lib)] + (["--release"] if release else [])
        assert_run(project.build_binary("listener-" + str(release), opts), 0, b"")
    expect_error("fn main() { let p = cptr_new(42) }", "E_FFI")
    expect_error("struct A { x: u32 }\nfn main() { let p = cptr_new(A(1))\n let q = cptr_member_unchecked(p,x) }", "E_FFI")


@test
def kernel_target_checked_objects():
    project = Scratch((ROOT / "examples/freestanding.tk").read_text())
    result = project.run_tick(["emit-kernel-object", "main.tk", "core.o"])
    assert result.returncode == 0, diagnostics(result)
    obj = project.path / "core.o"
    assert subprocess.check_output(["nm", "-u", str(obj)]) == b""
    subprocess.run(["python3", str(ROOT / "bootstrap/verify_kernel_object.py"), str(obj)], check=True)
    alias = project.run_tick(["emit-library-object", "main.tk", "alias.o", "--target", "x86_64-none"])
    assert alias.returncode == 0, diagnostics(alias)
    assert obj.read_bytes() == (project.path / "alias.o").read_bytes()
    entry = project.path / "entry.o"
    subprocess.run(["cc", "-c", str(ROOT / "bootstrap/freestanding_start.S"), "-o", str(entry)], check=True)
    exe = project.path / "freestanding"
    subprocess.run(["ld", "-o", str(exe), str(entry), str(obj)], check=True)
    assert_run(exe, 0, b"")
    # Generic instantiation, default expressions and branch folding all see
    # baremetal as its own target, not as Linux.
    project.write("main.tk", '''
const IS_KERNEL = target.os == baremetal
fn choose<T>(value: T): T {
    if target.os == baremetal { return value } else {
        print(99)
        return value
    }
}
fn default_value(value: u32 = if target.os == baremetal { 42 } else { 0 }): u32 { return value }
export "C" fn target_probe(): u32 {
    if IS_KERNEL and target.os != linux and target.os != windows and target.arch == x86_64 {
        return choose(default_value())
    }
    return 0
}
''')
    result = project.run_tick(["emit-kernel-object", "main.tk", "target.o"])
    assert result.returncode == 0, diagnostics(result)
    result = project.run_tick(["emit-library-object", "main.tk", "hosted.o"])
    assert result.returncode == 0, diagnostics(result)
    for name, expected in [("target", 42), ("hosted", 0)]:
        runner = project.write("runner.c", f"unsigned target_probe(void); int main(void) {{ return target_probe() == {expected} ? 0 : 1; }}\n")
        binary = project.path / (name + "-runner")
        subprocess.run(["cc", str(runner), str(project.path / (name + ".o")), "-o", str(binary)], check=True)
        assert_run(binary, 0, b"")
    invalid = [
        ('export "C" fn probe() { print(42) }', "E_KERNEL_OPERATION"),
        ('export "C" fn probe(x: f64): f64 { return x }', "E_KERNEL_TYPE"),
        ('export "C" fn probe() { mut a: u8[] = array_new() }', "E_KERNEL_TYPE"),
        ('extern "C" fn getpid(): i32\nexport "C" fn probe(): i32 { return getpid() }', "E_KERNEL_OPERATION"),
        ('extern "C" fn tick_kernel_flags(): u64\nexport "C" fn probe(): u64 { return tick_kernel_flags() }', "E_KERNEL_OPERATION"),
    ]
    for source, code in invalid:
        project.write("main.tk", source)
        result = project.run_tick(["emit-kernel-object", "main.tk", "rejected.o"])
        assert result.returncode != 0 and f"error[{code}]" in diagnostics(result), diagnostics(result)
        assert not (project.path / "rejected.o").exists()


@test
def kernel_address_and_sdk_bridges():
    project = Scratch((ROOT / "bootstrap/kernel_address_conformance.tk").read_text())
    result = project.run_tick(["emit-kernel-object", "main.tk", "address.o"])
    assert result.returncode == 0, diagnostics(result)
    obj = project.path / "address.o"
    subprocess.run(["python3", str(ROOT / "bootstrap/verify_kernel_object.py"), str(obj)], check=True)
    runner = project.write("runner.c", "int tick_address_test(void); int main(void) { return tick_address_test(); }\n")
    exe = project.path / "address-runner"
    subprocess.run(["cc", str(runner), str(obj), "-o", str(exe)], check=True)
    assert_run(exe, 0, b"")
    project.write("main.tk", '''
use std.mem.raw
use std.sys.kernel
export "C" fn bridge_probe(base: usize): i32 {
    if not kernel.supported() { return 1 }
    if (kernel.flags() & 2) == 0 { return 2 }
    kernel.pause()
    let region = raw.assume_mapped(base,8,true) else { return 3 }
    if not region.write32(0,42) { return 4 }
    if region.write32(1,99) or region.write32(8,99) { return 5 }
    let value = region.read32(0) else { return 6 }
    if value != 42 { return 7 }
    let ro = region.subregion(0,4) else { return 8 }
    if ro.write32(0,0) { return 9 }
    if raw.syscall6(39) != none { return 10 }
    return 0
}
''')
    result = project.run_tick(["emit-kernel-object", "main.tk", "bridges.o"])
    assert result.returncode == 0, diagnostics(result)
    obj = project.path / "bridges.o"
    symbols = {line.split()[-1] for line in subprocess.check_output(["nm", "-u", str(obj)], text=True).splitlines()}
    assert symbols == {"tick_kernel_flags", "tick_kernel_pause", "tick_raw_load32", "tick_raw_store32"}, symbols
    bridge_objects = []
    for name in ["raw", "kernel"]:
        bridge = project.path / (name + ".o")
        subprocess.run(["cc", "-c", str(ROOT / f"native/system/x86_64_{name}.S"), "-o", str(bridge)], check=True)
        bridge_objects.append(str(bridge))
    runner = project.write("runner.c", "#include <stdint.h>\nint bridge_probe(uintptr_t); int main(void) { uint64_t area=0; return bridge_probe((uintptr_t)&area); }\n")
    exe = project.path / "bridge-runner"
    subprocess.run(["cc", str(runner), str(obj), *bridge_objects, "-o", str(exe)], check=True)
    # Only unprivileged flags/pause and real RAM are executed on the host.
    assert_run(exe, 0, b"")


@test
def kernel_limine_elf_layout():
    import struct
    project = Scratch('''
use std.sys.kernel
export "C" fn kernel_main() {
    kernel.port_write8(0x3f8,65)
    kernel.halt()
}
''')
    result = project.run_tick(["build-kernel", "main.tk", "kernel.elf"])
    assert result.returncode == 0, diagnostics(result)
    image = project.path / "kernel.elf"
    data = image.read_bytes()
    assert data[:6] == b"\x7fELF\x02\x01"
    kind, machine = struct.unpack_from("<HH", data, 16)
    assert (kind, machine) == (2, 62)
    entry, phoff = struct.unpack_from("<QQ", data, 24)
    size, count = struct.unpack_from("<HH", data, 54)
    assert size == 56 and count == 3
    loads = [struct.unpack_from("<IIQQQQQQ", data, phoff+i*size) for i in range(count)]
    assert all(p[0] == 1 and p[3] >= 0xffffffff80000000 and p[1] != 7 for p in loads), loads
    assert any(p[1] == 5 and p[3] <= entry < p[3] + p[6] for p in loads)
    assert any(p[1] == 6 and p[6] >= 65536 for p in loads)
    assert struct.pack("<QQQ", 0xf9562b2d5c95a6c8, 0x6a7b384944536bdc, 3) in data
    assert subprocess.check_output(["nm", "-u", str(image)]) == b""
    assembly = subprocess.check_output(["objdump", "-d", str(image)], text=True)
    assert not re.search(r"\b(?:syscall|sysenter)\b|%[xyz]mm\d+", assembly)
    # Building again must not clobber a file, and a wrong entry signature
    # must be rejected before an output is published.
    result = project.run_tick(["build-kernel", "main.tk", "kernel.elf"])
    assert result.returncode != 0 and image.read_bytes() == data
    project.write("main.tk", 'export "C" fn kernel_main(a: u32): u32 { return a }')
    result = project.run_tick(["build-kernel", "main.tk", "bad.elf"])
    assert result.returncode != 0 and "E_KERNEL_ENTRY" in diagnostics(result), diagnostics(result)
    assert not (project.path / "bad.elf").exists()
    project.write("main.tk", 'export "C" fn not_kernel() {}')
    result = project.run_tick(["build-kernel", "main.tk", "missing.elf"])
    assert result.returncode != 0 and not (project.path / "missing.elf").exists()


@test
def kernel_boot_sdk():
    project = Scratch('''
use std.boot.limine
use std.bits.wide
use std.mem.raw
export "C" fn probe(base: usize): i32 {
    let region = raw.assume_mapped(base,16,true) else { return 1 }
    let words = raw.words32(region,4,writable: true) else { return 2 }
    if not words.write(3,42) or words.write(4,3) { return 3 }
    let last = words.read(3) else { return 4 }
    if last != 42 or words.read(4) != none { return 4 }
    if raw.words32(region,1,offset: 1) != none { return 5 }
    if raw.words64(region,3) != none { return 6 }
    let ro = raw.words16(region,8) else { return 7 }
    if ro.write(0,1) { return 8 }
    let whole = wide.extract(0xffffffffffffffff,0,64) else { return 9 }
    if whole != 0xffffffffffffffff { return 9 }
    let field = wide.insert(0,3,62,2) else { return 10 }
    if field != 0xc000000000000000 { return 10 }
    if wide.insert(0,4,62,2) != none or wide.extract(0,64,1) != none { return 11 }
    let map = limine.memory_map() else { return 12 }
    if map.length() != 1 or map.entry(1) != none { return 13 }
    let entry = map.entry(0) else { return 14 }
    if not entry.usable() or entry.address() != 4096 or entry.length() != 8192 { return 15 }
    let hhdm = limine.direct_map_offset() else { return 16 }
    if hhdm != 0xffff800000000000 { return 16 }
    let screen = limine.framebuffer() else { return 17 }
    if screen.width() != 2 or screen.height() != 2 { return 18 }
    if not screen.pixel(1,1,0x12,0x34,0x56) or screen.pixel(2,0,1,2,3) { return 19 }
    if limine.framebuffer(1) != none { return 20 }
    return 0
}
export "C" fn invalid(): i32 {
    if limine.memory_map() != none { return 1 }
    if limine.framebuffer() != none { return 2 }
    return 0
}
''')
    result = project.run_tick(["emit-kernel-object", "main.tk", "boot.o"])
    assert result.returncode == 0, diagnostics(result)
    runner = project.write("runner.c", '''
#include <stdint.h>
#include <stddef.h>
static uint64_t area[2], entry[3]={4096,8192,0}, hhdm[2]={0,0xffff800000000000ULL};
static uint32_t pixels[6];
static struct { uint64_t addr,w,h,pitch; uint16_t bpp; uint8_t model,rs,r,gs,g,bs,b; }
    frame={(uintptr_t)pixels,2,2,12,32,1,8,16,8,8,8,0};
static uintptr_t entries[]={ (uintptr_t)entry }, frames[]={ (uintptr_t)&frame };
static uint64_t map[]={0,1,(uintptr_t)entries}, fb[]={0,1,(uintptr_t)frames};
static int bad;
uintptr_t tick_boot_hhdm(void){return (uintptr_t)hhdm;}
uintptr_t tick_boot_memmap(void){return bad ? 0 : (uintptr_t)map;}
uintptr_t tick_boot_framebuffer(void){return (uintptr_t)fb;}
int probe(uintptr_t); int invalid(void);
int main(void){
    int code=probe((uintptr_t)area);
    if(code) return code;
    if(pixels[4]!=0x123456 || pixels[2] || pixels[5]) return 21;
    bad=1; frame.r=8;
    return invalid();
}
''')
    exe = project.path / "boot-runner"
    subprocess.run(["cc", str(runner), str(project.path/"boot.o"), str(ROOT/"native/system/x86_64_raw.S"), "-o", str(exe)], check=True)
    assert_run(exe, 0, b"")


@test
def kernel_scaffold():
    project = Scratch("")
    result = project.run_tick(["new-kernel", "own"])
    assert result.returncode == 0, diagnostics(result)
    source = project.path / "own/kernel.tk"
    original = source.read_bytes()
    assert b'export "C" fn kernel_main()' in original
    assert b"protocol: limine" in (project.path/"own/limine.conf").read_bytes()
    result = project.run_tick(["new-kernel", "own"])
    assert result.returncode != 0 and source.read_bytes() == original
    result = project.run_tick(["build-kernel", "own/kernel.tk", "own/kernel.elf"])
    assert result.returncode == 0, diagnostics(result)
    assert (project.path/"own/kernel.elf").read_bytes()[:4] == b"\x7fELF"


@test
def kernel_cpu_queries():
    project = Scratch('''
use std.cpu.native as cpu
export "C" fn probe(): i32 {
    let info = cpu.cpuid(0) else { return 1 }
    if info.eax == 0 { return 2 }
    let widths = cpu.address_widths() else { return 3 }
    if widths.physical == 0 or widths.physical > 52 { return 4 }
    return 0
}
''')
    result = project.run_tick(["emit-kernel-object", "main.tk", "cpu.o"])
    assert result.returncode == 0, diagnostics(result)
    runner = project.write("runner.c", "int probe(void); int main(void) { return probe(); }\n")
    exe = project.path / "cpu-runner"
    subprocess.run(["cc", str(runner), str(project.path/"cpu.o"), str(ROOT/"native/system/x86_64_cpu.S"), "-o", str(exe)], check=True)
    assert_run(exe, 0, b"")


@test
def kernel_system_sdk():
    project = Scratch('''
use std.sys.state
use std.mem.mmio
use std.mem.paging
use std.sys.pci
use std.sys.acpi
use std.mem.raw
use std.sys.interrupt
export "C" fn probe(base: usize): i32 {
    let cell = state.cell(511) else { return 1 }
    let initial = cell.load() else { return 2 }
    if initial != 0 or state.cell(512) != none { return 3 }
    let previous = cell.exchange(23) else { return 4 }
    let added = cell.add(19) else { return 5 }
    let result = cell.load() else { return 6 }
    if previous != 0 or added != 23 or result != 42 { return 7 }
    let old = cell.compare_exchange(42,55) else { return 8 }
    if old != 42 { return 9 }
    let indices = paging.indices(0xffff800000001234) else { return 10 }
    if indices.pml4 != 256 or indices.pt != 1 or indices.offset != 564 { return 11 }
    if paging.indices(0x0000800000000000) != none { return 12 }
    let entry = paging.page_entry(4096,48,writable: true,executable: false,nx_supported: true) else { return 13 }
    if entry != 0x8000000000001003 { return 14 }
    if paging.page_entry(4097,48) != none or paging.page_entry(4096,48,executable: false) != none { return 15 }
    let config = pci.config_address(2,3,1,16) else { return 16 }
    if config != 0x80021910 or pci.config_address(0,32,0) != none { return 17 }
    let id = pci.identity(0x12348086) else { return 18 }
    if id.vendor != 0x8086 or id.device != 0x1234 or pci.identity(0xffffffff) != none { return 19 }
    let region = raw.assume_mapped(base,36) else { return 20 }
    let register = mmio.register32(region,0) else { return 20 }
    let word = register.read() else { return 20 }
    if word != 0x54445358 or register.write(1) or mmio.register32(region,1) != none { return 20 }
    if mmio.register32(region,0,writable: true) != none { return 20 }
    let table = acpi.header(region) else { return 21 }
    if table.signature != 0x54445358 or table.size != 36 { return 22 }
    if not interrupt.has_error_code(14) or interrupt.has_error_code(32) { return 23 }
    return 0
}
export "C" fn reject(base: usize): i32 {
    let region = raw.assume_mapped(base,36) else { return 1 }
    return if acpi.header(region) == none { 0 } else { 2 }
}
export "C" fn write_probe(base: usize): i32 {
    let region = raw.assume_mapped(base,36,true) else { return 1 }
    let reg = mmio.register16(region,0,readable: false,writable: true) else { return 2 }
    if reg.read() != none or not reg.write(42) { return 3 }
    return 0
}
export "C" fn root_probe(base: usize): i32 {
    let region = raw.assume_mapped(base,36) else { return 1 }
    let root = acpi.root(region) else { return 2 }
    if root.revision != 2 or root.xsdt != 0x12340000 { return 3 }
    return 0
}
''')
    result = project.run_tick(["emit-kernel-object", "main.tk", "system.o"])
    assert result.returncode == 0, diagnostics(result)
    runner = project.write("runner.c", '''
#include <stdint.h>
#include <stddef.h>
#include <string.h>
int probe(uintptr_t); int reject(uintptr_t); int root_probe(uintptr_t); int write_probe(uintptr_t);
int main(void) {
    uint32_t words[9]={0x54445358,36,1};
    unsigned char *p=(unsigned char*)words, sum=0;
    for(int i=0;i<36;i++) sum+=p[i];
    p[9]=(unsigned char)-sum;
    int status=probe((uintptr_t)words);
    if(status) return status;
    p[10]^=1;
    status=reject((uintptr_t)words);
    if(status) return status;
    uint64_t rsdp[5]={0};
    unsigned char *r=(unsigned char*)rsdp;
    memcpy(r,"RSD PTR ",8); r[15]=2; r[20]=36; rsdp[3]=0x12340000;
    sum=0;
    for(int i=0;i<20;i++) sum+=r[i];
    r[8]=(unsigned char)-sum;
    sum=0;
    for(int i=0;i<36;i++) sum+=r[i];
    r[32]=(unsigned char)-sum;
    status=root_probe((uintptr_t)rsdp);
    if(status) return status;
    status=write_probe((uintptr_t)words);
    if(status) return status;
    return (words[0]&0xffffu)==42 ? 0 : 60;
}
''')
    exe = project.path / "system-runner"
    subprocess.run(["cc", str(runner), str(project.path/"system.o"), str(ROOT/"native/system/x86_64_raw.S"), str(ROOT/"native/system/x86_64_kernel.S"), "-o", str(exe)], check=True)
    assert_run(exe, 0, b"")


@test
def kernel_interrupt_abi():
    project = Scratch('''
use std.sys.interrupt
export "C" fn kernel_main() {
    let _ = interrupt.install()
}
export "C" fn kernel_interrupt(vector: u64, error: u64, ip: u64): bool {
    return vector == 32
}
''')
    result = project.run_tick(["build-kernel", "main.tk", "interrupt.elf"])
    assert result.returncode == 0, diagnostics(result)
    elf = project.path/"interrupt.elf"
    symbols = subprocess.check_output(["nm", str(elf)], text=True)
    assert re.search(r"\bT kernel_interrupt$", symbols, re.M)
    assert "tick_irq_255" in symbols and "tick_interrupt_install" in symbols
    assembly = subprocess.check_output(["objdump", "-d", str(elf)], text=True)
    assert "iretq" in assembly and "lidt" in assembly and "lgdt" in assembly
    project.write("main.tk", 'export "C" fn kernel_interrupt(a: u32): bool { return true }')
    result = project.run_tick(["emit-kernel-object", "main.tk", "invalid.o"])
    assert result.returncode != 0 and "E_KERNEL_INTERRUPT" in diagnostics(result), diagnostics(result)
    project.write("main.tk", 'export "C" fn kernel_interrupt(a: u64, b: i64, c: u64): bool { return true }')
    result = project.run_tick(["emit-kernel-object", "main.tk", "invalid2.o"])
    assert result.returncode != 0 and "E_KERNEL_INTERRUPT" in diagnostics(result), diagnostics(result)


@test
def kernel_vm_runner_arguments():
    import os
    project = Scratch('export "C" fn kernel_main() {}')
    assets = project.path/"assets"
    assets.mkdir()
    for name in ["limine-bios.sys", "limine-bios-cd.bin"]:
        (assets/name).write_bytes(b"fixture")
    # Mock external tools only; the compiler and ELF link are real.
    xorriso = project.write("tools/xorriso", """#!/bin/sh
set -eu
while [ "$#" -gt 2 ]; do shift; done
[ "$1" = -o ]
root=$(dirname "$2")/iso
test -f "$root/boot/kernel.elf"
grep -q 'protocol: limine' "$root/boot/limine/limine.conf"
printf fixture > "$2"
""")
    limine = project.write("tools/limine", """#!/bin/sh
set -eu
[ "$1" = bios-install ] && test -f "$2"
""")
    qemu = project.write("tools/qemu-system-x86_64", """#!/bin/sh
set -eu
[ "$1" = -m ] && [ "$2" = 256M ] && [ "$3" = -cdrom ]
test -f "$4"
printf 'mock VM invoked\n'
""")
    for tool in [xorriso, limine, qemu]:
        tool.chmod(0o755)
    result = project.run_tick(["run-kernel", "main.tk"], env={
        "PATH": str(xorriso.parent)+":"+os.environ["PATH"],
        "TICK_LIMINE_DIR": str(assets),
    })
    assert result.returncode == 0 and b"mock VM invoked" in result.stdout, diagnostics(result)
    assert not list(project.path.glob(".tick-vm-*"))
    assert not (project.path/"kernel.elf").exists()

@test
def tick20_inferred_main_and_type_diagnostics():
    p = Scratch('fn main() { return 7 }')
    assert_run(p.build_binary("status"), 7, b"")
    p.write("main.tk", 'fn main() {\n if false { return 1 }\n print("ok")\n}')
    assert_run(p.build_binary("fallthrough"), 0, b"ok\n")
    p.write("main.tk", 'fn main() { return true }')
    result = p.run_tick(["check", "main.tk"])
    assert result.returncode == 1 and "expected i32, found bool" in diagnostics(result), diagnostics(result)
    p.write("main.tk", 'fn f() { return 1 }\nfn identity(value: text) { return value }\nfn main() { print(identity("hi"))\n print(f()) }')
    assert_run(p.build_binary("inferred"), 0, b"hi\n1\n")
    p.write("main.tk", 'fn f(): void { return 1 }\nfn main() {}')
    result = p.run_tick(["check", "main.tk"])
    assert result.returncode == 1 and "expected void, found i32" in diagnostics(result), diagnostics(result)

@test
def tick20_manifest_diagnostics():
    p = Scratch()
    p.write("project.tkc", '{\n project: { name: "test" }\n build: { target "x" }\n}\n')
    result = p.run_tick(["check"])
    assert result.returncode == 1 and "project.tkc:3:" in diagnostics(result) and "expected ':' or '='" in diagnostics(result), diagnostics(result)
    p.write("project.tkc", '{\n project: { name: "test" }\n build: { target: {target: "x"} }\n}\n')
    result = p.run_tick(["check"])
    assert result.returncode == 1 and "project.tkc:3:" in diagnostics(result) and "$.build.target: expected string, found object" in diagnostics(result), diagnostics(result)

@test
def tick20_native_expression_repl():
    p = Scratch()
    result = p.run_tick(["eval", "6 * 7"])
    assert result.returncode == 0 and b"42" in result.stdout.splitlines(), diagnostics(result)
    result = p.run_tick(["repl"], stdin=b"2 + 3\ntrue\n:quit\n")
    assert result.returncode == 0 and b"5" in result.stdout.splitlines() and b"true" in result.stdout.splitlines(), diagnostics(result)
    result = p.run_tick(["eval", "1 / 0"])
    assert result.returncode != 0 and "E303" in diagnostics(result), diagnostics(result)

@test
def tick20_c_header_binding():
    import shutil
    from harness import Skip
    if not shutil.which("gcc"):
        raise Skip("GCC is required for bind-c")
    p = Scratch('use project.bindings as c\nfn main() { print(c.abs(-42))\n let value: i64 = -9000000000\n print(c.labs(value)) }')
    p.write("api.h", """#include <stdint.h>
#include <stdbool.h>
int abs(int);
long labs(long);
void no_result(void);
bool flag(bool);
float scalar_f32(float);
int32_t fixed(int32_t);
int pointer(int *);
int variadic(int, ...);
int old();
static int hidden(int);
int alias(int) __asm__("different_name");
int swapped(int) __asm__("other");
int other(int) __asm__("swapped");
int alien(int) __attribute__((ms_abi));
""")
    result = p.run_tick(["bind-c", "api.h", "bindings.tk", "abs", "labs", "no_result", "flag", "scalar_f32", "fixed"])
    assert result.returncode == 0, diagnostics(result)
    generated = (p.path / "bindings.tk").read_text()
    assert 'fn abs(arg0: i32): i32' in generated and 'fn no_result(): void' in generated
    assert 'fn flag(arg0: bool): bool' in generated and 'fn scalar_f32(arg0: f32): f32' in generated
    result = p.run_tick(["check", "main.tk"])
    assert result.returncode == 0, diagnostics(result)
    result = p.run_tick(["bind-c", "api.h", "libc.tk", "abs", "labs"])
    assert result.returncode == 0, diagnostics(result)
    main = (p.path / "main.tk").read_text().replace("project.bindings", "project.libc")
    p.write("main.tk", main)
    assert_run(p.build_binary("binding"), 0, b"42\n9000000000\n")
    for symbols in [("pointer",), ("variadic",), ("old",), ("hidden",), ("alias",),
                    ("alien",), ("swapped", "other"), ("missing",), ("abs", "abs")]:
        result = p.run_tick(["bind-c", "api.h", "invalid.tk", *symbols])
        assert result.returncode != 0 and not (p.path / "invalid.tk").exists(), diagnostics(result)
    result = p.run_tick(["bind-c", "api.h", "bindings.tk", "abs"])
    assert result.returncode != 0 and (p.path / "bindings.tk").read_text() == generated

@test
def tick20_inference_lexical_locals_and_calls():
    p = Scratch('''
use project.helpers as h
struct Point {
    public x: i32
    public y: i32
}
type Counter = i64
const base = 3
fn construct() { return Point(4, 5) }
fn field() { let point = construct()
    return point.y }
fn constants() { return base + h.count }
fn alias(value: Counter) { return value }
fn void_effect() { return print("effect") }
fn arithmetic() { return 1 + 2 }
fn forward() { return later() }
fn local() {
    let value: i64 = 20
    let result = value + 2
    return result
}
fn shadow() {
    let value = "outer"
    if false {
        let value = 2
        print(value)
    }
    return value
}
fn conditional(flag: bool) { return if flag { 3 } else { 4 } }
fn typed_return(flag: bool, value: i64) {
    if flag { return 3 }
    return value
}
fn maybe(flag: bool) {
    if flag { return some(5) }
    return none
}
fn later() { return h.answer() }
fn main() {
    print(arithmetic())
    print(field())
    print(constants())
    print(alias(9))
    void_effect()
    print(forward())
    print(local())
    print(shadow())
    print(conditional(false))
    print(typed_return(false, 12))
    let n = maybe(true) else 0
    print(n)
}
''')
    p.write("helpers.tk", 'public const count = 6\npublic fn answer() { return 40 + 2 }')
    assert_run(p.build_binary("infer"), 0, b"3\n5\n9\n9\neffect\n42\n22\nouter\n4\n12\n5\n")
    p.write("main.tk", 'fn main() { return print("void") }')
    assert_run(p.build_binary("void"), 0, b"void\n")
    expect_error('fn f(x: i64) { return x + 1 }\nfn main() {}', "E305")
    expect_error('fn a() { return b() }\nfn b() { return a() }\nfn main() {}', "E_INFER")
    expect_error('fn f(x: bool) { if x { return "x" }\nreturn 5 }\nfn main() {}', "E_INFER")

@test
def tick20_repl_state_and_no_replay():
    p = Scratch()
    cells = [
        'fn once() { print("once")\n return 7 }',
        'let x = once()',
        'x + 5',
        'mut y: i32[0..=10] = 2',
        'y += 3',
        'y',
        'y = 50',
        'y',
        'x = 100',
        'x',
        'let flag = true',
        'flag',
        "let ch = '☃'",
        'ch',
        'let precise = 0.12345678901234567',
        'precise == 0.12345678901234567',
        'let narrow: f32 = 0.1',
        'narrow == f32(0.1)',
        r'let message = "a {{b}} @@line@@ \n\t\u{2603} \" \\"',
        'message',
        ':begin',
        'fn twice(n: i32[0..=100]) {',
        '    return n * 2',
        '}',
        ':end',
        'twice(y)',
        'const scale = 8',
        'scale + y',
        ':vars',
        ':reset',
        'x',
        ':quit',
    ]
    # The first multiline function also uses the explicit multiline protocol.
    cells = [':begin', *cells[0].splitlines(), ':end', *cells[1:]]
    result = p.run_tick(["repl"], stdin=("\n".join(cells)+"\n").encode())
    assert result.returncode == 0, diagnostics(result)
    lines = result.stdout.splitlines()
    assert lines.count(b"once") == 1, diagnostics(result)
    assert b"12" in lines and lines.count(b"5") == 2 and b"7" in lines and lines.count(b"true") >= 3, diagnostics(result)
    assert b"10" in lines and b"13" in lines and "☃".encode() in lines, diagnostics(result)
    assert b"a {b} @line@" in result.stdout and "☃".encode() in result.stdout, diagnostics(result)
    assert b"mut y: i32[0..=10] = 5" in result.stdout, diagnostics(result)
    assert "E305" in diagnostics(result) and "E210" in diagnostics(result) and "unknown name `x`" in diagnostics(result), diagnostics(result)

@test
def tick20_wasm_scalar_module():
    import shutil
    from harness import Skip
    p = Scratch('''
fn last(n: i32[0..=10]): i32[0..=10] {
    mut result: i32[0..=10] = 0
    for i in 0..n { result = i }
    return result
}
fn choose(flag: bool): i32[3..=7] { return if flag { 7 } else { 3 } }
fn pick(a: i32, b: i32, c: i32 = 9): i32 {
    return if a == 2 { b } else { c }
}
fn narrow_u(value: u8): u8 { return ~value }
fn narrow_i(value: i8): i8 { return ~value }
fn forever(): bool { return forever() }
fn mixed(n: i32, value: f32): f32 { return f32(n) + value }
fn codepoint(c: char): u32 { return u32(c) }
export "C" fn floating(value: f32): f32 {
    let n: f32 = 2.0
    let r = mixed(value: value, n: 3)
    return if r > n { r * n } else { -r }
}
export "C" fn character(): u32 { return codepoint('☃') }
export "C" fn wide_signed(value: i64): i64 { return value >> 1 }
export "C" fn wide_unsigned(value: u64): u64 { return value >> 1 }
export "C" fn widen(value: i32): i64 { return i64(value) }
export "C" fn min64(): i64 { return -9223372036854775808 }
export "C" fn double_value(value: f64): f64 {
    let a: f32 = 0.5
    return value * f64(a) + f64(i64(9007199254740992))
}
export "C" fn address_bits(): u32 { let n: usize = 4294967295
 return u32(n) }
export "C" fn answer(): i32 { return 42 }
export "C" fn signed_shift(value: i32): i32 { return value >> 1 }
export "C" fn unsigned_shift(value: u32): u32 { return value >> 1 }
export "C" fn narrow_unsigned(): i32 { return i32(narrow_u(1)) }
export "C" fn narrow_signed(): i32 { return i32(narrow_i(1)) }
export "C" fn named(): i32 { return pick(b: 7, a: pick(b: 2, a: 2)) }
export "C" fn reordered(): i32 { return pick(c: 3, b: pick(c: 5, b: 4, a: 2), a: 2) }
export "C" fn lazy(): i32 {
    if false and forever() { return 1 }
    return 2
}
fn main() {
    if target.arch == wasm32 and target.os == wasm and target.cpu == "generic" {
        return choose(true) + last(5)
    } else { return 1 }
}
''')
    target = ["--target", "wasm32-unknown-unknown"]
    result = p.run_tick(["check", "main.tk", *target])
    assert result.returncode == 0, diagnostics(result)
    result = p.run_tick(["build", "main.tk", *target, "-o", "main.wasm"])
    assert result.returncode == 0, diagnostics(result)
    blob = (p.path / "main.wasm").read_bytes()
    assert blob[:8] == b"\0asm\1\0\0\0"
    result = p.run_tick(["build", "main.tk", *target, "-o", "main.wasm"])
    assert result.returncode != 0 and (p.path / "main.wasm").read_bytes() == blob
    assert_run(p.build_binary("native"), 1, b"")
    result = p.run_tick(["build", "main.tk", *target, "--release", "-o", "release.wasm"])
    assert result.returncode == 0, diagnostics(result)
    node = shutil.which("node")
    if not node:
        raise Skip("compiled Wasm header; Node.js runtime unavailable")
    js = """
const fs = require('fs');
const data = fs.readFileSync(process.argv[1]);
if (!WebAssembly.validate(data)) throw Error('invalid module');
const module = new WebAssembly.Module(data);
if (WebAssembly.Module.imports(module).length) throw Error('unexpected imports');
const ex = new WebAssembly.Instance(module).exports;
const actual = [ex.main(), ex.answer(), ex.signed_shift(-8), ex.unsigned_shift(-1) >>> 0,
    ex.narrow_unsigned(), ex.narrow_signed(), ex.named(), ex.reordered(), ex.lazy(), ex.floating(1.5), ex.character()];
const expected = [11, 42, -4, 2147483647, 254, -2, 7, 4, 2, 9, 9731];
if (JSON.stringify(actual) !== JSON.stringify(expected)) throw Error(JSON.stringify(actual));
if (ex.wide_signed(-8n) !== -4n || ex.wide_unsigned(-1n) !== 9223372036854775807n ||
    ex.widen(-42) !== -42n || ex.min64() !== -9223372036854775808n ||
    ex.double_value(4) !== 9007199254740994 || (ex.address_bits() >>> 0) !== 4294967295) throw Error('wide scalar failure');
"""
    for artifact in ("main.wasm", "release.wasm"):
        subprocess.run([node, "-e", js, artifact], cwd=p.path, check=True, capture_output=True, timeout=20)

@test
def tick20_wasm_rejects_unsupported_and_preserves_checks():
    p = Scratch()
    target = ["--target", "wasm32-unknown-unknown"]
    cases = [
        ('fn main() { print("no host console") }', "E_WASM_UNSUPPORTED"),
        ('extern "C" fn flag(value: bool): bool\nfn main() { if flag(true) { return 1 }\n return 0 }', "E_WASM_UNSUPPORTED"),
        ('export "C" fn value(x: bool): bool { return x }\nfn main() {}', "E_WASM_UNSUPPORTED"),
        ('export "C" fn value(x: u8): u8 { return x }\nfn main() {}', "E_WASM_UNSUPPORTED"),
        ('fn main() { let x: i32 = 2147483647\n return x + 1 }', "E305"),
        ('fn main() { let x: usize = 4294967296\n return 0 }', "E305"),
    ]
    for source, code in cases:
        p.write("main.tk", source)
        result = p.run_tick(["build", "main.tk", *target, "-o", "invalid.wasm"])
        assert result.returncode != 0 and code in diagnostics(result), diagnostics(result)
        assert not (p.path/"invalid.wasm").exists()
    p.write("main.tk", 'fn main() { return 42 }')
    p.write("project.tkc", '{project: {name: "wasm", entry: "main.tk"}, build: {target: "wasm32-unknown-unknown"}}')
    result = p.run_tick(["build"])
    assert result.returncode == 0, diagnostics(result)
    built = list((p.path/"build").glob("tick-build-*/program.wasm"))
    assert len(built) == 1 and built[0].read_bytes()[:8] == b"\0asm\1\0\0\0"
    result = p.run_tick(["clean"])
    assert result.returncode == 0 and not built[0].exists(), diagnostics(result)

@suite.test
def tick20_terminal_diagnostic_color_and_tabs():
    scratch = Scratch('fn main() {\n\tlet x: text = 123\n}\n')
    plain = scratch.run_tick(["check", "main.tk"], env={"TICK_COLOR": "never"})
    assert plain.returncode == 1 and b"error[E215]" in plain.stderr, plain
    assert b"\x1b" not in plain.stderr and b"\t" not in plain.stderr
    lines = plain.stderr.splitlines()
    assert lines[1].index(b"123") == lines[2].index(b"^"), lines
    colored = scratch.run_tick(["check", "main.tk"], env={"TICK_COLOR": "always"})
    assert colored.returncode == 1 and b"\x1b[1;31merror[E215]\x1b[0m" in colored.stderr, colored
    assert b"\x1b[1;31m^^^\x1b[0m" in colored.stderr, colored
    auto = scratch.run_tick(["check", "main.tk"], env={"TICK_COLOR":"auto","TERM":"xterm","NO_COLOR":"1"})
    assert auto.returncode == 1 and b"\x1b" not in auto.stderr, auto
    scratch.write("main.tk", 'fn main() {\n    let x: text = 123 // ' + chr(27) + '[2J\n}\n')
    hostile = scratch.run_tick(["check", "main.tk"],env={"TICK_COLOR":"never"})
    assert hostile.returncode == 1 and b"\x1b" not in hostile.stderr, hostile

@test
def tick20_inferred_main_implicit_status_cleans_up():
    scratch = Scratch('''
struct State { public count: u64 }
fn finish() { print("cleanup") }
fn main() {
    let mut values: State[] = array_new()
    defer finish()
    if not values.push(State(1)) { return 1 }
    let value = values.get(0) else { return 2 }
    print(value.count)
}
''')
    for flags, name in [((), "debug"), (("--release",), "release")]:
        assert_run(scratch.build_binary(name,flags),0,b"1\ncleanup\n")

@test
def tick20_discard_binding_not_a_named_local():
    scratch = Scratch('''
fn side_effect(value: i32): i32 {
    print(value)
    return value
}
fn maybe(): i32? { return none }
fn main() {
    let _ = side_effect(1)
    let _ = maybe() else side_effect(2)
    let _ = side_effect(3)
}
''')
    assert_run(scratch.build_binary("discard"),0,b"1\n2\n3\n")
    result = Scratch('fn main() {\n    let _ = 1\n    print(_)\n}').run_tick(["check","main.tk"])
    assert result.returncode == 1 and "unknown" in diagnostics(result), result

@test
def tick20_cooperative_task_executor():
    scratch = Scratch('''
use std.task

fn worker(f: task.Frame, now: u64): task.Step {
    print(f.a)
    if f.pc == 0 {
        return task.suspend(task.frame(1,f.a,0,0,0),10)
    }
    return task.ready(i32(f.a & 127))
}

fn main() {
    let mut tasks: task.Task[] = array_new()
    let a = task.spawn_with_frame(tasks,worker,task.frame(0,11,0,0,0)) else error cause { return 1 }
    let b = task.spawn_with_frame(tasks,worker,task.frame(0,22,0,0,0)) else error cause { return 2 }
    let c = task.spawn_with_frame(tasks,worker,task.frame(0,33,0,0,0)) else error cause { return 3 }
    if not task.cancel(tasks,c) { return 4 }
    let first = task.advance(tasks,100) else error cause { return 5 }
    let early = task.advance(tasks,109) else error cause { return 6 }
    let later = task.advance(tasks,110) else error cause { return 7 }
    let finished = task.advance(tasks,999) else error cause { return 8 }
    if first != 2 or early != 0 or later != 2 or finished != 0 { return 9 }
    let x = task.outcome(tasks,a) else { return 10 }
    let y = task.outcome(tasks,b) else { return 11 }
    let z = task.outcome(tasks,c) else { return 12 }
    if x.status != task.completed() or x.value != 11 or y.status != task.completed() or y.value != 22 or z.status != task.canceled() { return 13 }
    if task.cancel(tasks,a) or task.next_deadline(tasks) != none { return 14 }
    let d = task.spawn_with_frame(tasks,worker,task.frame(0,44,0,0,0)) else error cause { return 15 }
    let _ = task.run(tasks) else error cause { return 16 }
    let w = task.outcome(tasks,d) else { return 17 }
    if w.status != task.completed() or w.value != 44 { return 18 }
}
''')
    for flags, name in [((), "debug"), (("--release",), "release")]:
        assert_run(scratch.build_binary(name,flags),0,b"11\n22\n11\n22\n44\n44\n")

@test
def tick20_pruning_retains_callback_representation():
    scratch = Scratch('''
fn target(value: text) { print(value) }
fn call_unused(callback: fn(text): void) { callback("not reached") }
fn unused() { call_unused(target) }
fn main() { print(42) }
''')
    for switches, name in [(("--release",), "release"), (("--prune-functions",), "prune"), (("--whole-program",), "whole")]:
        assert_run(scratch.build_binary(name,switches),0,b"42\n")

@test
def tick20_native_async_timer_coroutines():
    scratch = Scratch('''
use std.task
use project.worker

async fn canceled_job(): i32 {
    print("cancelled task executed")
    await task.sleep(1)
    return 99
}
fn main() {
    let mut tasks: task.Task[] = array_new()
    let future = worker.work(10,-3)
    print("created")
    let id = task.schedule(tasks,future) else error cause { return 1 }
    let other = task.schedule(tasks,worker.work(5,7)) else error cause { return 2 }
    let canceled = task.schedule(tasks,canceled_job()) else error cause { return 3 }
    if not task.cancel(tasks,canceled) { return 4 }
    let a = task.advance(tasks,100) else error cause { return 5 }
    let b = task.advance(tasks,105) else error cause { return 6 }
    let c = task.advance(tasks,110) else error cause { return 7 }
    let d = task.advance(tasks,115) else error cause { return 8 }
    if a != 2 or b != 1 or c != 2 or d != 1 { return 9 }
    let x = task.outcome(tasks,id) else { return 10 }
    let y = task.outcome(tasks,other) else { return 11 }
    if x.status != task.completed() or y.status != task.completed() { return 12 }
    print(x.value)
    print(y.value)
}
''')
    scratch.write("worker.tk",'''
use std.task
public async fn work(delay: u32, initial: i32): i32 {
    let mut value: i32 = initial
    print(value)
    await task.sleep(delay)
    value = 42
    print(value)
    await task.sleep(5)
    return value // original source comment
}
''')
    for flags, name in [((), "debug"), (("--release",), "release")]:
        assert_run(scratch.build_binary(name,flags),0,b"created\n-3\n7\n42\n42\n42\n42\n")

@test
def tick20_async_diagnostics_and_safety():
    for src, expected in [
        ("async fn f(): i32 {\n return \"wrong\"\n}", "E215"),
        ("async fn f(): i32 {\n await 5\n return 1\n}", "E215"),
        ("async fn f(): i32 {\n let value: text = \"bad\"\n return 1\n}", "E_ASYNC"),
        ("async fn f(): i32 {\n if true { await task.sleep(1) }\n return 1\n}", "E_ASYNC"),
        ("async fn f(): i32 {\n let d: u32 = 1\n defer print(d)\n return 1\n}", "E_ASYNC"),
        ("async fn f(): i32 {\n await task.sleep(1)\n}", "E_ASYNC"),
        ("async fn f(): i32 {\n return\n}", "E_ASYNC"),
        ("fn main() { await task.sleep(1) }", "E_ASYNC"),
    ]:
        scratch = Scratch("use std.task\n" + src + ("\nfn main() {}\n" if "fn main" not in src else "\n"))
        result = scratch.run_tick(["check","main.tk"])
        assert result.returncode == 1 and f"error[{expected}]" in diagnostics(result), diagnostics(result)
        assert "main.tk:" in diagnostics(result), diagnostics(result)
        assert "_tick_async_poll" not in diagnostics(result), diagnostics(result)

@test
def tick20_async_join_value_cancellation_and_cycles():
    scratch = Scratch('''
use std.task
async fn child(): i32 {
    let value = -17
    await task.sleep(10)
    return value
}
async fn parent(id: u64): i32 {
    let a = 1
    let b = 2
    let c = 3
    let d = 4
    let e = 5
    let f = 6
    let g = 7
    let h = 8
    let i = 9
    let j = 10
    let k = 11
    let l = 12
    let m = 13
    let timer = await task.sleep(0)
    let result = await task.join(id)
    if timer != 0 or a != 1 or b != 2 or c != 3 or d != 4 or e != 5 or f != 6 or g != 7 or h != 8 or i != 9 or j != 10 or k != 11 or l != 12 or m != 13 { print(999) }
    print(result)
    return result
}
fn main() {
    let mut tasks: task.Task[] = array_new()
    let a = task.schedule(tasks,child()) else error cause { return 1 }
    let b = task.schedule(tasks,parent(a)) else error cause { return 2 }
    let doomed = task.schedule(tasks,child()) else error cause { return 3 }
    let waiter = task.schedule(tasks,parent(doomed)) else error cause { return 4 }
    let _ = task.advance(tasks,100) else error cause { return 5 }
    if not task.cancel(tasks,doomed) { return 6 }
    let _ = task.advance(tasks,109) else error cause { return 7 }
    let _ = task.advance(tasks,110) else error cause { return 8 }
    let result = task.outcome(tasks,b) else { return 9 }
    let canceled = task.outcome(tasks,waiter) else { return 10 }
    if result.status != task.completed() or result.value != -17 or canceled.status != task.canceled() { return 11 }
    let cycle_a = task.schedule(tasks,parent(5)) else error cause { return 12 }
    let cycle_b = task.schedule(tasks,parent(4)) else error cause { return 13 }
    let _ = task.run(tasks) else error cause { return 14 }
    let x = task.outcome(tasks,cycle_a) else { return 15 }
    let y = task.outcome(tasks,cycle_b) else { return 16 }
    if x.status != task.failed() or y.status != task.failed() { return 17 }
}
''')
    for flags, name in [((), "debug"), (("--release",), "release")]:
        assert_run(scratch.build_binary(name,flags),0,b"-17\n")


@test
def tick20_async_entry_point():
    scratch = Scratch("""
use std.task
async fn main() {
    print("start")
    let wait = await task.sleep(2)
    print(wait)
    return 7
}
""")
    for flags, name in [((), "debug"), (("--release",), "release")]:
        assert_run(scratch.build_binary(name,flags),7,b"start\n0\n")
    scratch = Scratch("async fn main() { print(42) }")
    assert_run(scratch.build_binary("void"),0,b"42\n")
    scratch = Scratch("async fn main(x: i32) { return x }")
    result = scratch.run_tick(["check","main.tk"])
    assert result.returncode == 1 and "async main must have no parameters" in diagnostics(result), diagnostics(result)

@test
def tick20_recursive_callable_record_layout():
    scratch = Scratch("""
struct Frame { value: i32 }
struct Step {
    poll: fn(Frame): Step
    frame: Frame
}
fn work(f: Frame): Step { return Step(work,f) }
fn main() {
    let s = work(Frame(42))
    let callback = s.poll
    let next = callback(s.frame)
    print(next.frame.value)
}
""")
    for name, flags in [("debug",()),("release",("--release",))]:
        assert_run(scratch.build_binary(name,flags),0,b"42\n")
    expect_error("struct Recursive { item: Recursive }\nfn main() {}", "E225")
    expect_error("struct Wrong { callback: fn(i32): Missing }\nfn main() {}", "E204")

@test
def tick20_direct_async_composition():
    scratch = Scratch("""
use std.task
use project.worker
async fn middle(x: i32): i32 {
    let value = await worker.child(x)
    return value
}
async fn main() {
    print("start")
    let value = await middle(-42)
    print(value)
    await worker.child(7)
    return 0
}
""")
    scratch.write("worker.tk", """
use std.task
public async fn child(x: i32): i32 {
    print(x)
    await task.sleep(1)
    return x
}
""")
    for name, flags in [("debug",()),("release",("--release",))]:
        assert_run(scratch.build_binary(name,flags),0,b"start\n-42\n-42\n7\n")

@test
def tick20_direct_async_owned_cancellation():
    scratch = Scratch("""
use std.task
async fn leaf(): i32 {
    print("leaf")
    await task.sleep(100)
    print("must not resume")
    return 1
}
async fn branch(): i32 {
    let value = await leaf()
    print("branch must not resume")
    return value
}
async fn parent(): i32 {
    let value = await branch()
    print("parent must not resume")
    return value
}
fn main() {
    let mut tasks: task.Task[] = array_new()
    let id = task.schedule(tasks,parent()) else error cause { return 1 }
    let _ = task.advance(tasks,100) else error cause { return 2 }
    let _ = task.advance(tasks,100) else error cause { return 3 }
    let _ = task.advance(tasks,100) else error cause { return 4 }
    if tasks.len() != 3 or not task.cancel(tasks,id) { return 5 }
    let _ = task.advance(tasks,1000) else error cause { return 6 }
    for i in usize(0)..tasks.len() {
        let result = task.outcome(tasks,i) else { return 7 }
        if result.status != task.canceled() { return 8 }
    }
    let invalid = task.schedule(tasks,task.sleep(1))
    let _ = invalid else error cause { return 0 }
    return 9
}
""")
    for name, flags in [("debug",()),("release",("--release",))]:
        assert_run(scratch.build_binary(name,flags),0,b"leaf\n")

@test
def tick20_default_parameter_type_inference():
    p = Scratch('''use project.api as api
fn greeting(name = "World") { return name }
fn count(n = -7, flag = true) { return if flag { n } else { 0 } }
fn letter(c = 'a') { return c }
fn fraction(x = 1.5) { return x }
fn imported() { return api.number() }
fn main() {
    print(greeting())
    print(greeting(name: "Tick"))
    print(count())
    print(count(flag: false))
    print(letter())
    print(imported())
    if fraction() != 1.5 { return 1 }
}
''')
    p.write("api.tk", 'public fn number(n = 42) { return n }')
    assert_run(p.build_binary("inferred-defaults"), 0, b"World\nTick\n-7\n0\na\n42\n")
    for source, message in [
        ('fn f(x = none) {}\nfn main() {}', 'cannot infer parameter type'),
        ('extern "C" fn f(x = 1): i32\nfn main() {}', 'require explicit types'),
        ('fn f<T>(x: T, y = 1) {}\nfn main() {}', 'generic parameters with defaults require an explicit type'),
        ('fn f(x = 1) {}\nfn main() { f(true) }', 'expected i32, found bool'),
    ]:
        p.write("main.tk", source)
        result = p.run_tick(["check", "main.tk"])
        assert result.returncode == 1 and message in diagnostics(result), diagnostics(result)

@test
def tick20_async_default_parameters():
    p = Scratch('''use std.task
async fn child(n = -7, flag = true, duration: u32 = 1): i32 {
    await task.sleep(duration)
    return if flag { n } else { 0 }
}
async fn main() {
    let a = await child()
    print(a)
    let b = await child(flag: false, n: 9)
    print(b)
}
''')
    assert_run(p.build_binary("async-defaults"), 0, b"-7\n0\n")
    p.write("main.tk", 'async fn bad(x = "text") {}\nfn main() {}')
    result = p.run_tick(["check", "main.tk"])
    assert result.returncode == 1 and "async parameter inference supports i32 and bool" in diagnostics(result), diagnostics(result)

@test
def tick20_async_early_return():
    p = Scratch('''use std.task
async fn choose(n: i32): i32 {
    if n < 0 {
        return -1
    }
    await task.sleep(1)
    for i in 0..3 {
        if i32(i) == n { return n }
    }
    return 42
}
async fn main() {
    let a = await choose(-3)
    print(a)
    let b = await choose(2)
    print(b)
    let c = await choose(7)
    print(c)
}
''')
    for name, flags in [("debug",()),("release",("--release",))]:
        assert_run(p.build_binary(name, flags), 0, b"-1\n2\n42\n")
    p.write("main.tk", 'async fn f(n: bool): i32 {\n if n { return 1 }\n}\nfn main() {}')
    result = p.run_tick(["check", "main.tk"])
    assert result.returncode == 1 and "must return a value" in diagnostics(result), diagnostics(result)

@test
def tick20_wasm_host_imports():
    import shutil
    from harness import Skip
    p = Scratch('''fn ordinary(n: i32[0..=10]) { return n + 1 }
extern "C" fn host_add(a: i32, b: i32): i32
extern "C" fn host_log(n: i32)
extern "C" fn host_wide(n: i64): i64
extern "C" fn host_float(x: f64): f64
export "C" fn wide(n: i64): i64 { return host_wide(n) }
export "C" fn floating(n: f64): f64 { return host_float(n) }
fn main() {
    let result = host_add(b: ordinary(2), a: ordinary(7))
    host_log(result)
    return result
}
''')
    node = shutil.which("node")
    target = ["--target", "wasm32-unknown-unknown"]
    for output, flags in [("debug.wasm", []), ("release.wasm", ["--release"])]:
        result = p.run_tick(["build", "main.tk", *target, *flags, "-o", output])
        assert result.returncode == 0, diagnostics(result)
        if not node:
            raise Skip("Wasm compiled; Node.js runtime unavailable")
        js = """
const fs = require('fs');
const m = new WebAssembly.Module(fs.readFileSync(process.argv[1]));
const names = WebAssembly.Module.imports(m).map(x => x.module + '.' + x.name).sort();
if (names.join(',') !== 'env.host_add,env.host_float,env.host_log,env.host_wide') throw Error(names);
let log = [];
const e = new WebAssembly.Instance(m,{env:{
  host_add:(a,b)=>a*10+b, host_log:x=>log.push(x),
  host_wide:x=>x+2n, host_float:x=>x*1.5
}}).exports;
if(e.main()!==83 || log.join(',')!=='83' || e.wide(9007199254740993n)!==9007199254740995n || e.floating(4)!==6)
 throw Error('host ABI or function indices wrong');
"""
        subprocess.run([node,"-e",js,output],cwd=p.path,check=True,capture_output=True,timeout=20)
    for source in [
        'extern "C" fn narrow(x: u8): u8\nfn main() { return i32(narrow(1)) }',
        'extern "C" fn variadic(x: i32, ...): i32\nfn main() { return variadic(1, 2) }',
    ]:
        p.write("main.tk",source)
        result = p.run_tick(["build","main.tk",*target,"-o","invalid.wasm"])
        assert result.returncode == 1 and "E_WASM_UNSUPPORTED" in diagnostics(result), diagnostics(result)

@test
def tick20_text_equality():
    p = Scratch('''const same = "a" == "a"
const different = "a" != "b"
fn identity(value: text) { return value }
fn trace(value: text) { print(value)
    return value
}
fn eq(a: text, b: text, result: bool = a == b) { return result }
fn main() {
    print(same and different)
    print(trace("Ω") == trace("Ω"))
    print(identity("a") != identity("b"))
    print(identity("") == identity(""))
    print(identity("aa") == identity("a"))
    print(eq("Ω","Ω"))
    print(eq("Ω","o"))
}
''')
    expected = "true\nΩ\nΩ\ntrue\ntrue\ntrue\nfalse\ntrue\nfalse\n".encode()
    for name, flags in [("debug",()),("release",("--release",))]:
        assert_run(p.build_binary(name, flags), 0, expected)
    for target in ["aarch64-linux-gnu","i686-unknown-linux-gnu","x86_64-pc-windows-gnu","i686-pc-windows-gnu"]:
        result = p.run_tick(["emit-object","main.tk",target+".o","--target",target])
        assert result.returncode == 0, diagnostics(result)
    p.write("main.tk", '''fn main() {
    let arg = arg_at(0) else ""
    let generated = "{arg}"
    print(generated == arg)
}''')
    assert_run(p.build_binary("heap"),0,b"true\n")
    p.write("main.tk", 'fn main() { print("a" < "b") }')
    result = p.run_tick(["check","main.tk"])
    assert result.returncode == 1 and "E216" in diagnostics(result), diagnostics(result)

@test
def beta1_cli_and_lexical_diagnostics():
    p = Scratch('fn main() { print("missing) }\n')
    result = p.run_tick(["check","main.tk"])
    message = diagnostics(result)
    assert result.returncode != 0 and "main.tk:1:" in message and "unterminated quoted literal" in message, message
    result = p.run_tick(["build","--not-an-option"])
    assert result.returncode == 2 and "unknown option: --not-an-option" in diagnostics(result), diagnostics(result)
    result = p.run_tick(["build","--target"])
    assert result.returncode == 2 and "missing value" in diagnostics(result), diagnostics(result)
    result = p.run_tick(["build","--help"])
    assert result.returncode == 0 and b"Usage: tick build" in result.stdout, diagnostics(result)
    result = p.run_tick(["help","update"])
    assert result.returncode == 0 and b"Usage: tick update" in result.stdout, diagnostics(result)
    p.write("broken.tkc", '{project: {name: "test" entry: }}')
    result = p.run_tick(["fmt","broken.tkc"])
    assert result.returncode != 0 and "broken.tkc:1:" in diagnostics(result), diagnostics(result)

@test
def beta1_suggestions_and_lexical_recovery():
    p = Scratch('fn main() {\n let width = 12\n print(widht)\n}')
    result = p.run_tick(["check","main.tk"])
    assert result.returncode != 0 and 'did you mean `width`?' in diagnostics(result), diagnostics(result)
    p.write("main.tk", 'fn size(width: i32): i32 { return width }\nfn main() { print(size(widht: 12)) }')
    result = p.run_tick(["check","main.tk"])
    assert result.returncode != 0 and 'did you mean `width`?' in diagnostics(result), diagnostics(result)
    p.write("main.tk", 'fn main() {\n print("first)\n print("second)\n}\n')
    result = p.run_tick(["check","main.tk"])
    message = diagnostics(result)
    assert result.returncode != 0 and message.count("unterminated quoted literal") == 2 and "main.tk:2:" in message and "main.tk:3:" in message, message
    result = p.run_tick(["build","--profile","fast"])
    assert result.returncode == 2 and "expected debug or release" in diagnostics(result), diagnostics(result)

@test
def beta2_independent_function_diagnostics():
    p = Scratch('''fn first(): i32 { return "wrong" }
fn second(): bool { return "wrong" }
fn third(): i32 { return "wrong" }
fn main(): i32 { return 0 }
''')
    result = p.run_tick(["check","main.tk"])
    message = diagnostics(result)
    assert result.returncode != 0 and message.count("error[E215]") == 3, message
    assert all(f"main.tk:{line}:" in message for line in (1,2,3)), message
    result = p.run_tick(["build","main.tk","-o","bad"])
    assert result.returncode != 0 and not (p.path/"bad").exists(), diagnostics(result)
    p.write("main.tk", '''fn first(): i32 { return 1 }
fn second(): bool { return true }
fn main(): i32 { print(first())\n return 0 }
''')
    assert_run(p.build_binary("good"),0,b"1\n")

@test
def beta2_migrate_compatible_syntax():
    original = '''fn main() {
    let mut x = 1
    if false { x = 2 } elif true { x = 3 }
    // let mut elif
    print("let mut elif")
    print(x)
}
'''
    expected = original.replace("    let mut x", "    mut x").replace("} elif true", "} else if true")
    p = Scratch(original)
    result = p.run_tick(["migrate","main.tk"])
    assert result.returncode == 0 and result.stdout.decode() == expected, diagnostics(result)
    assert (p.path/"main.tk").read_text() == original
    assert p.run_tick(["migrate","main.tk","--check"]).returncode == 1
    result = p.run_tick(["migrate","main.tk","-o","new.tk"])
    assert result.returncode == 0, diagnostics(result)
    assert (p.path/"new.tk").read_text() == expected
    assert p.run_tick(["migrate","new.tk","--check"]).returncode == 0
    assert p.run_tick(["migrate","main.tk","-o","new.tk"]).returncode != 0
    p.write("main.tk", expected)
    assert_run(p.build_binary("migrated"),0,b"let mut elif\n3\n")
    p.write("main.tk", 'fn main() { print("unterminated) }')
    result = p.run_tick(["migrate","main.tk","-o","broken.tk"])
    assert result.returncode != 0 and not (p.path/"broken.tk").exists()

@test
def beta2_argument_syntax_diagnostics():
    p = Scratch('fn draw(width: i32, height: i32) {}\nfn main() { draw(100 200) }')
    result = p.run_tick(["check","main.tk"])
    message = diagnostics(result)
    assert result.returncode != 0 and "main.tk:2:" in message and "did you forget a comma?" in message, message
    p.write("main.tk", 'fn draw(width: i32) {}\nfn main() { draw("width": 100) }')
    result = p.run_tick(["check","main.tk"])
    message = diagnostics(result)
    assert result.returncode != 0 and "main.tk:2:" in message and "must not be quoted" in message, message
    p.write("main.tk", 'fn draw(width: i32, height: i32) { print(width)\n print(height) }\nfn main() { draw(width: 100, height: 200) }')
    assert_run(p.build_binary("arguments"),0,b"100\n200\n")

@test
def beta2_json_diagnostic_records():
    import json
    source = 'fn first(): i32 { return "не число" }\nfn second(): bool { return "wrong" }\nfn main() {}\n'
    p = Scratch(source)
    result = p.run_tick(["check","main.tk"],env={"TICK_DIAGNOSTICS":"json","TICK_COLOR":"always"})
    assert result.returncode != 0, diagnostics(result)
    records = [json.loads(line) for line in result.stderr.splitlines() if line.startswith(b"{")]
    assert len(records) == 2, diagnostics(result)
    first = records[0]
    assert first["severity"] == "error" and first["code"] == "E215" and first["path"].endswith("main.tk"), first
    assert first["start"]["line"] == 1 and first["end"]["line"] == 1, first
    data = source.encode()
    span = data[first["start"]["byte"]:first["end"]["byte"]].decode()
    assert "не число" in span, (first,span)
    assert records[1]["start"]["line"] == 2, records
    assert b"\x1b" not in result.stderr, diagnostics(result)
    result = p.run_tick(["check","main.tk"],env={"TICK_DIAGNOSTICS":"text","TICK_COLOR":"never"})
    assert b"error[E215]" in result.stderr and b"^" in result.stderr

@test
def beta2_migrate_legacy_tokens():
    p = Scratch('''use project.api
fn main() {
    loop {
        if !false&&true||false { print(api::value()) }
        break
    }
    print("pub loop && || ! ::")
    // pub loop && || ! ::
}
''')
    p.write("api.tk","pub fn value(): i32 { return 7 }\n")
    for name in ("main.tk","api.tk"):
        result = p.run_tick(["migrate",name])
        assert result.returncode == 0, diagnostics(result)
        assert p.run_tick(["migrate",name,"--check"]).returncode == 1
        p.write(name,result.stdout)
        assert p.run_tick(["migrate",name,"--check"]).returncode == 0
    assert "// pub loop && || ! ::" in (p.path/"main.tk").read_text()
    assert_run(p.build_binary("legacy"),0,b"7\npub loop && || ! ::\n")
    p.write("main.tk","fn main() { $ }")
    result = p.run_tick(["migrate","main.tk"])
    assert result.returncode != 0 and not result.stdout

@test
def beta2_inferred_optional_binding_results():
    p = Scratch('''fn number(flag: bool): i64? {
    if flag { return some(i64(42)) }
    return none
}
fn choose(flag: bool) {
    let value = number(flag) else 0
    return value
}
fn otherwise(flag: bool) {
    let value = number(flag) else { return i64(9) }
    return value
}
fn text_value() {
    let value = some("Tick") else "other"
    return value
}
fn main() {
    print(choose(true))
    print(choose(false))
    print(otherwise(false))
    print(text_value())
}
''')
    assert_run(p.build_binary("optional-inference"),0,b"42\n0\n9\nTick\n")
    expect_error('fn f() { let v = some(1) else "wrong"\n return v }\nfn main() {}', "E215")

@test
def beta2_inferred_index_results():
    p = Scratch('''fn first(values: ref i64[2]) { return values[0] }
fn forward(values: ref i64[2]) { return first(values) }
fn bytes(values: ref u8[2]) { return values[1] }
fn fixed() {
    let values: i64[2] = [3, 4]
    return values[1]
}
fn inferred() {
    let values = ["Tick", "Glide"]
    return values[0]
}
fn main() {
    let values: i64[2] = [7, 8]
    let octets: u8[2] = [2, 9]
    print(first(values))
    print(forward(values))
    print(bytes(octets))
    print(fixed())
    print(inferred())
}
''')
    assert_run(p.build_binary("index-result"),0,b"7\n7\n9\n4\nTick\n")
    expect_error('fn f() { let a = [1, "bad"]\n return a[0] }\nfn main() {}', "E215")
    expect_error('fn f() { let a = [1, 2]\n return a }\nfn main() {}', "E_INFER")

@test
def beta2_diagnostics_cli_format():
    import json
    p = Scratch('fn main() { let n: i32 = "wrong" }')
    for args in (["--diagnostics=json"], ["--diagnostics","json"]):
        result = p.run_tick(["check","main.tk",*args],env={"TICK_DIAGNOSTICS":"text"})
        assert result.returncode == 1, diagnostics(result)
        records = [json.loads(line) for line in result.stderr.splitlines() if line.startswith(b"{")]
        assert len(records) == 1 and records[0]["code"] == "E215", diagnostics(result)
    result = p.run_tick(["check","main.tk","--diagnostics=text"],env={"TICK_DIAGNOSTICS":"json"})
    assert result.returncode == 1 and b"error[E215]" in result.stderr, diagnostics(result)
    for args in (["--diagnostics"], ["--diagnostics=xml"], ["--diagnostics=json","--diagnostics=text"]):
        result = p.run_tick(["check","main.tk",*args])
        assert result.returncode == 2, diagnostics(result)
    result = p.run_tick(["run","main.tk","--","--diagnostics=json"],env={"TICK_DIAGNOSTICS":"text"})
    assert result.returncode == 1 and b"error[E215]" in result.stderr, diagnostics(result)
    result = p.run_tick(["check","--help"])
    assert b"--diagnostics" in result.stdout

@test
def beta2_independent_parser_diagnostics():
    p = Scratch('''fn first() { print(1 2) }
fn valid() { print(3) }
fn second() { let x = }
fn third() { print("name": 5) }
fn main() {}
''')
    result = p.run_tick(["check","main.tk"])
    message = diagnostics(result)
    assert result.returncode == 1 and message.count("error[E_SYNTAX]") == 3, message
    assert all(f"main.tk:{line}:" in message for line in (1,3,4)), message
    result = p.run_tick(["build","main.tk","-o","bad"])
    assert result.returncode != 0 and not (p.path/"bad").exists()
    p.write("main.tk", 'fn first() { print(1 2)\nfn second() { let x = }\n')
    result = p.run_tick(["check","main.tk"])
    assert result.returncode == 1 and diagnostics(result).count("error[E_SYNTAX]") == 1, diagnostics(result)
    p.write("main.tk", 'fn first() { print(1) }\nfn main() { first() }')
    assert_run(p.build_binary("good"),0,b"1\n")

@test
def beta2_inferred_result_handler_payload():
    p = Scratch('''use project.api
fn choose(flag: bool) {
    let value = api.read(flag) else error cause { return i64(11) }
    return value
}
fn message(flag: bool) {
    let value = api.message(flag) else error cause { return "fallback" }
    return value
}
fn main() {
    print(choose(true))
    print(choose(false))
    print(message(true))
    print(message(false))
}
''')
    p.write("api.tk",'''public fn read(flag: bool): Result<i64, text> {
    if flag { return i64(42) }
    return error("no value")
}
public fn message(flag: bool): Result<text, i32> {
    if flag { return "Tick" }
    return error(1)
}
''')
    assert_run(p.build_binary("handler-payload"),0,b"42\n11\nTick\nfallback\n")
    expect_error('fn read(): Result<i32, text> { return 1 }\nfn f() { let x = try read()\n return x }\nfn main() {}', "E_INFER")

@test
def beta2_manifest_semantic_diagnostics():
    import json
    p = Scratch("fn main() {}")
    cases = [
        ('project: {name: "test", entry: "main.tk"}\nprofiles: {debug: {optimization: 2}}\n', "$.profiles.debug.optimization", 2),
        ('project: {name: "test", entry: "main.tk"}\nlimits: {modules: 0}\n', "$.limits.modules", 2),
        ('project: {name: "test", entry: "missing.tk"}\n', "$.project.entry", 1),
        ('project: {name: "test", entry: "main.tk"}\nbuild: {target: "x86_64-linux-gnu", targets: ["x86_64-linux-gnu"]}\n', "$.build.targets", 2),
        ('project: {name: "test", entry: "main.tk"}\nbuild: {targets: ["x86_64-linux-gnu", "x86_64-linux-gnu"]}\n', "$.build.targets[1]", 2),
        ('project: {name: "test", entry: "main.tk"}\nbuild: {target: {name: "bad"}}\n', "$.build.target", 2),
    ]
    for manifest, field, line in cases:
        p.write("project.tkc",manifest)
        result = p.run_tick(["check"])
        message = diagnostics(result)
        assert result.returncode == 1 and f"project.tkc:{line}:" in message and field in message, message
        result = p.run_tick(["check","--diagnostics=json"])
        records = [json.loads(row) for row in result.stderr.splitlines() if row.startswith(b"{")]
        assert result.returncode == 1 and len(records) == 1, diagnostics(result)
        assert records[0]["code"] == "TKC_VALIDATION" and field in records[0]["message"] and records[0]["start"]["line"] == line, records

@test
def beta2_inferred_declared_method_results():
    p = Scratch('''use project.api
struct Point {
    value: i32
    fn read(self): i32 { return self.value }
}
fn local() {
    let point = Point(7)
    return point.read()
}
fn parameter(point: Point) { return point.read() }
fn imported() {
    let point = api.Point(9)
    return point.read()
}
fn main() {
    print(local())
    print(parameter(Point(8)))
    print(imported())
}
''')
    p.write("api.tk",'''public struct Point {
    public value: i32
    public fn read(self): i32 { return self.value }
}
''')
    assert_run(p.build_binary("method-inference"),0,b"7\n8\n9\n")
    p.write("main.tk",'''struct Point { value: i32
    fn change(ref mut self): i32 { return self.value }
}
fn f() { let p = Point(1)
 return p.change() }
fn main() {}
''')
    result = p.run_tick(["check","main.tk"])
    assert result.returncode == 1 and "E_BORROW" in diagnostics(result), diagnostics(result)
