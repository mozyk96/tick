"""Exercise compiler modules through the CLI and small Tick probes."""

import re

from harness import (
    ROOT, Scratch, Suite, assert_run, check_source, diagnostics, expect_error,
    run_with_input,
)

suite = Suite()
test = suite.test


def reject(project, code, location):
    result = project.run_tick(["check", "main.tk"])
    text = diagnostics(result)
    if result.returncode != 1 or f"error[{code}]" not in text or location not in text:
        raise AssertionError(f"expected {code} at {location}, got {text[:500]}")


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
        (" " * 1048577, "E_MODULE_IO", "main.tk:1:"),
    ]:
        project.write("player.tk", source)
        reject(project, code, location)
    project.write("main.tk", "use module(main)")
    reject(project, "E_MODULE_CYCLE", "main.tk:1:")


@test
def module_depth_count_and_source_limits():
    project = Scratch("use module(m0)")
    for i in range(33):
        project.write(f"m{i}.tk", f"use module(m{i + 1})")
    reject(project, "E_MODULE_LIMIT", "depth")
    for i in range(80):
        project.write(f"m{i}.tk", "")
    project.write("main.tk", "".join(f"use module(m{i})\n" for i in range(80)))
    reject(project, "E_MODULE_LIMIT", "main.tk:80:")
    status, _, text = check_source(" " * 1048577)
    if status != 1 or "cannot read source main.tk" not in text:
        raise AssertionError(text[:200])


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
    for expr in ["n", "1 + 2", "f()", "!true", "--1", "if true { 1 } else { 0 }"]:
        expect_error("const n = " + expr, "E_SYNTAX")
    expect_error("const n = 1\nn = 2", "E210")
    for source in [
        "(" * 512 + "1" + ")" * 512, "loop {" * 512 + "}" * 512,
        "1 + " * 512 + "1", "1 ** " * 512 + "1",
    ]:
        expect_error(source, "E_SYNTAX", "nesting limit")
    expect_error("\n" * 100001, "E_SYNTAX", "100001:1:")
    project = Scratch("""// first
const n: i8 = -128
let greeting = /* nested /* test */ */ "hé"
print(greeting)
print(if true { -2 ** 2 ** 3 } else { 1 + 2 * 3 })
print(0xA_B)
""".replace("\n", "\r\n"))
    assert_run(project.build_binary("precedence"), 0, "hé\n-256\n171\n".encode())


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
