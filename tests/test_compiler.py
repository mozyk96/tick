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
    project = Scratch("""
use module(api)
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
""")
    project.write("api.tk", "public use module(leaf)\n")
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
    project.write("nested/model.tk", "public struct Point { x: i32 }\n")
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


    native = Scratch("""
struct Point { x: i32
 y: i32 }
fn mark(x: i32): i32 {
    print(x)
    return x
}
export fn pass(a: Point, b: i32): Point {
    print(b)
    return a
}
fn main() {
    let p = pass(b: mark(3), a: Point(y: mark(2), x: mark(1)))
    print(p.x)
    print(p.y)
}
""")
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
        ("type A = u8[0..=100]\nexport fn f(x: A) {}", "E_FFI"),
        ("type A = u8[0..=100]\nextern fn f(): A", "E_FFI"),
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
        ("type A = i32[]\nextern fn f(a: A)", "E_FFI"),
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
    project.write("outer.tk", """pub use module(inner) as nested
use module(inner) as hidden
pub fn call(): i32 = 2
""")
    project.write("inner.tk", "pub fn value(): i32 = 3\nfn secret(): i32 = 4\n")
    prefix = "use module(outer) as alias\n"
    project.write("main.tk", prefix + "print(alias())\nprint(alias.nested.value())")
    assert_run(project.build_binary("aliases"), 0, b"2\n3\n")
    for call, code in [
        ("alias.hidden.value()", "E_MODULE_IMPORT"),
        ("alias.nested.secret()", "E_MODULE_PRIVATE"),
        ("alias.nested.missing()", "E_MODULE_CALL"),
        ("inner::value()", "E_MODULE_IMPORT"),
    ]:
        project.write("main.tk", prefix + f"print({call})")
        reject(project, code, "main.tk:2:")
    project.write("outer.tk", "fn call(): i32 = 2")
    project.write("main.tk", prefix + "print(alias())")
    reject(project, "E_MODULE_PRIVATE", "main.tk:2:")
    project.write("main.tk", """use module(left)
use module(right)
print(left::score())
print(right::score())
""")
    project.write("left.tk", """use module(shared)
fn helper(): i32 = shared::number()
pub fn score(): i32 {
    let absent: i32? = none
    let n = absent else { return helper() }
    return n
}
""")
    project.write("right.tk", "use module(shared)\npub fn score(): i32 = shared::number()")
    project.write("shared.tk", "pub fn number(): i32 = i32(7)")
    assert_run(project.build_binary("diamond"), 0, b"7\n7\n")
    project.write("shared.tk", "pub fn number(): i32 = root_helper()")
    project.write("main.tk", "use module(left)\nfn root_helper(): i32 = 7")
    reject(project, "E218", "shared.tk:1:")


@test
def module_import_errors_and_source_locations():
    use = "use module(player)\n"
    project = Scratch(use)
    reject(project, "E_MODULE_IO", "main.tk:1:")
    (project.path / "player.tk").symlink_to(Scratch().write("outside.tk", "pub fn f() {}"))
    reject(project, "E_MODULE_IO", "main.tk:1:")
    (project.path / "player.tk").unlink()
    project.write("main.tk", use * 2)
    reject(project, "E_MODULE_DUPLICATE", "main.tk:2:")
    project.write("main.tk", use)
    project.write("other.tk", use)
    for source, code, location in [
        ("use module(other)", "E_MODULE_CYCLE", "other.tk:1:"),
        ("fn main() {}", "E_MODULE_BODY", "player.tk:1:"),
        ("print(1)", "E_MODULE_BODY", "player.tk:1:"),
        ("\npub fn f(: i32 { return 1 }", "E_SYNTAX", "player.tk:2:"),
        ("\npub fn f(value: unknown) {}", "E204", "player.tk:2:17:"),
        ("pub fn i32(): i32 = 7", "E202", "player.tk:1:"),
    ]:
        project.write("player.tk", source)
        reject(project, code, location)
    project.write("main.tk", "use module(main)")
    reject(project, "E_MODULE_CYCLE", "main.tk:1:")


@test
def module_depth_count_and_source_limits():
    project = Scratch("use module(m0)")
    for i in range(256):
        project.write(f"m{i}.tk", f"use module(m{i + 1})")
    project.write("m255.tk", "")
    result = project.run_tick(["check", "main.tk"])
    assert result.returncode == 0, diagnostics(result)[:500]
    project.write("m255.tk", "use module(m256)")
    project.write("m256.tk", "")
    reject(project, "E_MODULE_LIMIT", "module import depth permits 256, observed at least 257")

    # Use trivia to exercise the byte limits independently of token count.
    comment = "/*" + "x" * (1 << 20) + "*/\n"
    for i in range(80):
        project.write(f"m{i}.tk", comment if i < 4 else "")
    imports = "".join(f"use module(m{i})\n" for i in range(80))
    project.write("main.tk", comment + imports + "print(42)\n")
    assert_run(project.build_binary("large"), 0, b"42\n")

    project = Scratch()
    entry = 'use module(dep) as first\nuse module(dep) as second\nprint(first::n())\n'
    dependency = 'pub fn n(): i32 = 7 /* γ */\n'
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

    project.write("main.tk", "use module(dep)\n")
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
        ("let é = 0b102", "1:9"), ("é\nmatch n {}", "2:1"),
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
        "(" * 512 + "1" + ")" * 512, "loop {" * 512 + "}" * 512,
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
        'fn f<T>(a: T): T { return a }\nlet x = 4\nprint(f(x))',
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
    functions = "".join(f"fn {name}<T>(x: T): T = x\n" for name in names)
    calls = "".join(f"fn use{i}(): i32 = {name}<i32>({i})\n" for i, name in enumerate(names))
    project = Scratch(functions + calls + "print(use512())\n")
    assert_run(project.build_binary("generic-storage"), 0, b"512\n")

    def configure(limit):
        project.write("project.tkc", 'project: {name: "generics", entry: "main.tk"}\n'
                      f"limits: {{generic-instances: {limit}}}\n")

    project.write("main.tk", "fn id<T>(x: T): T = x\nprint(id<i32>(3))\nprint(id<i32>(7))\n")
    configure(1)
    result = project.run_tick(["run"])
    assert result.returncode == 0 and b"3\n7\n" in result.stdout, diagnostics(result)[:500]
    project.write("main.tk", "fn id<T>(x: T): T = x\nprint(id<i32>(3))\nprint(id<u8>(7))\n")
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
    project = Scratch("fn f(): i32 = 4\nfn main(): i32 = f()")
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
    source = """use module(division)
fn show(d: u64, width: u8) {
    let rule = division::magic(d, width) else {
        print("-")
        return
    }
    print(rule.multiplier)
    print(rule.shift)
}
fn main() {
"""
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
    project.write("main.tk", "let n = checked_cast<u8>(1)\n")
    result = project.run_tick(["emit-object", "main.tk", "cast-arm.o", "--target", "aarch64-linux-gnu"])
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
