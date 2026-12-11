use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("tick-test-{}-{now}-{serial}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PROGRAM: &str = r#"
fn inc(x: u8): u8 {
    if x < 255 {
        return x + 1
    }
    return x
}

fn bounded(x: u8[0..10]): u8[0..11] = x + 1
fn choose(active: bool): text = if active { "λ" } else { "inactive" }
fn quotient_large(x: u8): bool = x != 0 && 100 / x > 1
fn square(x: f64): f64 = x * x
fn echo(x: text): text = x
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
    loop {
        print(echo(choose(quotient_large(0))))
        break
    }
    print(echo(choose(quotient_large(2))))
    print(inc(255))
    print(bounded(10))
    print(square(1.5))
    print(2 ** 8)
    print(false && show_side_effect())
    print(true || show_side_effect())
    let minimum: i64 = -9223372036854775807 - 1
    print(minimum + 9223372036854775807 == -1)
    return 7
}
"#;

fn tick(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tick"));
    command.current_dir(dir);
    command
}

#[test]
fn native_elf_and_optimization_equivalence() {
    let tmp = Scratch::new();
    for (name, release) in [("debug", false), ("release", true)] {
        let exe = tmp.join(name);
        tick::compile(PROGRAM, &exe, "generic", release).unwrap();
        let data = fs::read(&exe).unwrap();
        assert_eq!(&data[..6], b"\x7fELF\x02\x01");
        assert_eq!(u16::from_le_bytes([data[18], data[19]]), 62); // EM_X86_64
        let run = Command::new(&exe).output().unwrap();
        assert_eq!(run.status.code(), Some(7));
        assert_eq!(
            run.stdout,
            "20\ninactive\nλ\n255\n11\n2.25\n256\nfalse\ntrue\ntrue\n".as_bytes()
        );
        assert!(run.stderr.is_empty());
    }
}

#[test]
fn record_construction_calls_and_field_checks() {
    let tmp = Scratch::new();
    let source = r#"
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
fn flag(): Flag = Flag(true)
fn main(): i32 {
    let mut pair = Pair(3, 4)
    pair = Pair(pair.right, pair.left)
    if flag().value {
        print(pair.left)
        print(pair.right)
    }
    return read(forward(7))
}
"#;
    for (name, release) in [("debug", false), ("release", true)] {
        let exe = tmp.join(name);
        tick::compile(source, &exe, "generic", release).unwrap();
        let output = Command::new(exe).output().unwrap();
        assert_eq!(output.status.code(), Some(7));
        assert_eq!(output.stdout, b"4\n3\nnode\n1.25\n");
    }
    for (source, code) in [
        ("struct Bad { child: Bad }", "E225"),
        ("struct Bad {\nchild: u8\nchild: u8\n}", "E225"),
        ("struct A { x: u8 }\nprint(A(1).missing)", "E225"),
        ("struct A { x: u8 }\nfn f(n: u8): u8 = A(n + 1).x", "E305"),
    ] {
        let error = tick::check(source).expect_err("expected a diagnostic");
        assert_eq!(error.code, code, "{error:?}");
    }
}

#[test]
fn fixed_arrays_check_bounds_and_exclusive_arguments() {
    let tmp = Scratch::new();
    let source = r#"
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
    if !rewrite(entries, 1) { return 2 }
    let first = lookup(entries, 0) else { return 3 }
    let last = lookup(entries, 1) else { return 4 }
    print(first.name)
    print(last.name)
    print(last.value)
    let bytes: u8[3] = array_fill(66, 3)
    if !write_bytes(bytes) { return 5 }
    let flags = array_fill(false, 1)
    let flag = array_get(flags, 0) else { return 6 }
    print(flag)
    let scores: f32[2] = array_fill(1.25, 2)
    let score = array_get(scores, 1) else { return 7 }
    print(score)
    let _ = lookup(entries, 2) else { return 0 }
    return 8
}
"#;
    for (name, release) in [("debug", false), ("release", true)] {
        let exe = tmp.join(name);
        tick::compile(source, &exe, "generic", release).unwrap();
        let output = Command::new(exe).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(
            output.stdout,
            b"fill once\ninitial\nwritten\n2.5\nBBBfalse\n1.25\n"
        );
    }
    for (source, code) in [
        ("let a = array_fill(1, 2)\narray_set(a, 0, 2)", "E210"),
        ("fn f(a: i32[2]) {}\nlet a = array_fill(1, 3)\nf(a)", "E223"),
        (
            "fn f(a: mut i32[2], b: i32[2]) {}\nlet mut a = array_fill(1, 2)\nf(a, a)",
            "E223",
        ),
        ("fn f(): i32[2] {}", "E223"),
        ("let a = array_fill(1, 0)", "E223"),
        ("fn f(x: u8) { let a = array_fill(x + 1, 2) }", "E305"),
    ] {
        let error = tick::check(source).expect_err("expected a diagnostic");
        assert_eq!(error.code, code, "{error:?}");
    }
}

#[test]
fn growable_arrays_preserve_values_and_scope_boundaries() {
    let tmp = Scratch::new();
    let source = r#"
struct Entry { key: usize }
fn get_first(entries: Entry[]): usize {
    let first = array_get(entries, 0) else { return 0 }
    return first.key
}
fn early(): usize {
    let mut owned: Entry[] = array_new()
    if !array_push(owned, Entry(9)) { return 0 }
    return get_first(owned)
}
fn populate(entries: mut Entry[]): bool {
    let count: usize = 120
    for index in 0..count {
        if !array_push(entries, Entry(index)) { return false }
    }
    return true
}
fn main(): i32 {
    let mut bytes: u8[] = array_new()
    if array_len(bytes) != 0 { return 1 }
    if !array_push(bytes, 255) { return 2 }
    if !array_push(bytes, 17) { return 3 }
    if !array_set(bytes, 1, 18) { return 4 }
    if array_set(bytes, 2, 90) { return 5 }
    let first = array_get(bytes, 0) else { return 6 }
    let last = array_get(bytes, 1) else { return 7 }
    if first != 255 || last != 18 || array_len(bytes) != 2 { return 8 }
    for i in 0..20 {
        let mut entries: Entry[] = array_new()
        if !populate(entries) || array_len(entries) != 120 { return 9 }
        let entry = array_get(entries, 119) else { return 10 }
        if entry.key != 119 { return 11 }
        if i == 11 { break }
        if i < 5 { continue }
    }
    if early() != 9 { return 12 }
    let _ = array_get(bytes, 2) else { return 0 }
    return 13
}
"#;
    for (name, release) in [("debug", false), ("release", true)] {
        let exe = tmp.join(name);
        tick::compile(source, &exe, "generic", release).unwrap();
        let output = Command::new(exe).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
    }
    for (source, code) in [
        ("let a: i32[] = array_new()\narray_push(a, 4)", "E210"),
        ("let mut a = array_fill(1, 2)\narray_push(a, 4)", "E223"),
        ("let a = array_new()", "E223"),
        (
            "fn f(a: mut i32[], b: i32[]) {}\nlet mut a: i32[] = array_new()\nf(a, a)",
            "E223",
        ),
        ("fn f(): i32[] {}", "E223"),
        ("let a: i32[] = array_new()\nlet b = a", "E223"),
    ] {
        let error = tick::check(source).expect_err("expected a diagnostic");
        assert_eq!(error.code, code, "{error:?}");
    }
}

#[test]
fn constructed_text_outlives_its_input_and_releases_copies() {
    let tmp = Scratch::new();
    let source = r#"
struct Message { value: text }
fn make(byte: u8): text? {
    let mut bytes: u8[] = array_new()
    if !array_push(bytes, 195) || !array_push(bytes, byte) { return none }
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
    if !array_push(dynamic, second) { return 1 }
    if !array_set(fixed, 0, second) { return 2 }
    if array_set(fixed, 2, Message(word(169))) { return 3 }
    let early = array_get(dynamic, 0) else { return 4 }
    if !array_set(dynamic, 0, first) { return 5 }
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
"#;
    for (name, release) in [("debug", false), ("release", true)] {
        let exe = tmp.join(name);
        tick::compile(source, &exe, "generic", release).unwrap();
        let output = Command::new(exe).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(output.stdout, "é\nö\né\nö\ninvalid\n!\n".as_bytes());
    }
    #[cfg(feature = "cranelift-reference")]
    {
        let input = tmp.join("text.tk");
        let exe = tmp.join("reference");
        fs::write(&input, source).unwrap();
        let build = tick(&tmp.0)
            .arg("build")
            .arg(input)
            .args(["--backend", "cranelift", "--release", "-o"])
            .arg(&exe)
            .output()
            .unwrap();
        assert!(build.status.success(), "{build:?}");
        let output = Command::new(exe).output().unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(output.stdout, "é\nö\né\nö\ninvalid\n!\n".as_bytes());
    }
}

#[test]
fn static_failures_are_diagnostic() {
    let cases = [
        (
            "let a: u8 = 200\nlet b: u8 = 100\nlet c: u8 = a + b",
            "E305",
            "suggested type: u16",
        ),
        ("fn f(x: u8): u8 = 10 / x", "E303", "divisor may be zero"),
        ("fn f(x: u8): u8 = x << 8", "E303", "shift count"),
        ("fn f(x: i8): i8 = x / -1", "E303", "signed minimum"),
        ("fn f(x: u8): u8 = x + 1", "E305", "1..256"),
        ("fn f(x: u8[0..5]) {}\nf(6)", "E305", "expected range: 0..5"),
        ("let a: u8[0..5] = 6", "E305", "calculated result: 6"),
        (
            "fn f(x: bool): i32 { if x { return 3 } }",
            "E301",
            "does not return",
        ),
        ("fn main() {}\nprint(1)", "E201", "explicit main"),
        ("let x = 1\nx = 2", "E210", "immutable"),
        ("let x: i128 = 1", "E204", "not supported"),
        ("fn f(x: i32): u8 = u8(x)", "E305", "expected range: 0..255"),
        (
            "let name = \"Tick\"\nlet s = \"{name}\"",
            "E220",
            "only supported in a literal directly passed to `print`",
        ),
        ("checked_div(3, 0)", "E221", "unused optional value"),
        ("let x = some(1) else {}", "E222", "must exit"),
        ("let x = none", "E221", "expected optional type"),
    ];
    for (code, id, message) in cases {
        let err = tick::check(code).unwrap_err();
        assert_eq!(err.code, id, "{code}: {err:?}");
        assert!(err.message.contains(message), "{code}: {err:?}");
        assert!(err.render("case.tk", code).contains("case.tk:"));
    }
    let overflow = tick::check(cases[0].0).unwrap_err();
    assert!(
        overflow
            .message
            .contains("expected range: 0..255; calculated result: 300")
    );
    for malformed in [
        "let x = (",
        "print(\"",
        "/*",
        "let r = &mut data",
        "unsafe {}",
        "fn f() -> i32 { return 1 }",
        "print(1);",
        "let x = none?",
    ] {
        assert!(tick::check(malformed).is_err(), "{malformed}");
    }
}

#[test]
fn safety_proof_joins_paths_and_honors_budget() {
    let unsafe_join = "fn f(flag: bool): u8 {
        let mut x: u8 = 250
        if flag { x = 255 }
        return x + 1
    }";
    let err = tick::check(unsafe_join).unwrap_err();
    assert_eq!(err.code, "E305");
    assert!(err.message.contains("251..256"));

    let mut large = String::new();
    for i in 0..320 {
        large.push_str(&format!("let x{i} = 0\n"));
    }
    large.push_str(&"if true {}\n".repeat(320));
    let err = tick::check(&large).unwrap_err();
    assert_eq!(err.code, "E304");
    assert!(err.message.contains("could not be proven"));
}

#[test]
fn ranges_checked_operations_and_options() {
    let tmp = Scratch::new();
    let program = r#"
fn maybe_text(on: bool): text? = if on { some("Tick\0native") } else { none }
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
"#;
    let expected = b"12\n255\n256\n{Tick\0native}\nmissing\ncannot divide\n0\ncannot divide\noverflow\nunderflow\n7\nsigned overflow\n-6\n";
    for (name, cpu, release) in [("debug", "generic", false), ("release", "native", true)] {
        let exe = tmp.join(name);
        tick::compile(program, &exe, cpu, release).unwrap_or_else(|error| match error {
            tick::CompileError::Diagnostic(d) => panic!("{}", d.render("options.tk", program)),
            tick::CompileError::Backend(s) => panic!("{s}"),
        });
        let run = Command::new(exe).output().unwrap();
        assert!(run.status.success());
        assert_eq!(run.stdout, expected);
    }
}

#[test]
fn local_modules_link_and_preserve_diagnostic_paths() {
    let tmp = Scratch::new();
    let entry = tmp.join("main.tk");
    fs::write(&entry, "use module(player)\nprint(player::score(5))\n").unwrap();
    let player = tmp.join("player.tk");
    fs::write(&player, "use module(bonus)\npub fn score(value: u8[0..50]): u16 = u16(value) + bonus::points()\nfn secret(): u8 = 77\n").unwrap();
    let bonus = tmp.join("bonus.tk");
    fs::write(&bonus, "pub fn points(): u16[0..99] = 8\n").unwrap();
    let run = tick(&tmp.0).args(["run", "main.tk"]).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(run.stdout, b"13\n");

    let error =
        tick::check_source_at(&entry, "use module(player)\nprint(player::secret())").unwrap_err();
    assert!(
        error.contains("main.tk:2") && error.contains("E_MODULE_PRIVATE"),
        "{error}"
    );

    fs::write(&bonus, "pub fn points(): u16[0..99] = 100\n").unwrap();
    let source = fs::read_to_string(&entry).unwrap();
    let error = tick::check_source_at(&entry, &source).unwrap_err();
    assert!(
        error.contains("bonus.tk:1") && error.contains("E305"),
        "{error}"
    );

    fs::write(&bonus, "use module(player)\npub fn points(): u16 = 8\n").unwrap();
    let error = tick::check_source_at(&entry, &source).unwrap_err();
    assert!(error.contains("E_MODULE_CYCLE"), "{error}");
}

#[test]
fn cli_scaffolds_checks_builds_and_runs() {
    let tmp = Scratch::new();
    let version = tick(&tmp.0).arg("--version").output().unwrap();
    assert_eq!(
        version.stdout,
        concat!("tick ", env!("CARGO_PKG_VERSION"), "\n").as_bytes()
    );
    let create = tick(&tmp.0).args(["new", "hello"]).output().unwrap();
    assert!(
        create.status.success(),
        "{:?}",
        String::from_utf8_lossy(&create.stderr)
    );
    let project = tmp.join("hello");
    assert!(
        tick(&project)
            .arg("check")
            .output()
            .unwrap()
            .status
            .success()
    );
    let run = tick(&project)
        .args(["run", "--release", "--", "example"])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{:?}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(run.stdout.ends_with(b"Hello, Tick!\n"));
    let target = tick(&project)
        .args(["build", "--target", "riscv64-unknown-linux-gnu"])
        .output()
        .unwrap();
    assert!(!target.status.success());
    assert!(String::from_utf8_lossy(&target.stderr).contains("unsupported target"));
    let feature = tick(&project).args(["build", "--lto"]).output().unwrap();
    assert!(!feature.status.success());
    assert!(
        tick(&project)
            .arg("clean")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(project.join("src/main.tk").is_file());
}

#[test]
fn process_run_and_args_work() {
    let tmp = Scratch::new();
    let child_src = tmp.join("child.tk");
    fs::write(
        &child_src,
        "fn main(): i32 {\n\
         \tlet n = arg_count()\n\
         \tif n == 0 { return 10 }\n\
         \tlet s = arg_at(0) else { return 12 }\n\
         \tif text_len(s) != 5 { return 11 }\n\
         \tlet b0 = text_byte(s, 0) else { return 13 }\n\
         \tlet b4 = text_byte(s, 4) else { return 14 }\n\
         \tif b0 == 104 && b4 == 111 { return 42 }\n\
         \treturn 15\n\
         }\n",
    )
    .unwrap();
    let child_bin = tmp.join("child");
    let build_child = tick(&tmp.0)
        .args(["build", "child.tk", "--backend", "native", "-o", "child"])
        .output()
        .unwrap();
    assert!(
        build_child.status.success(),
        "{}",
        String::from_utf8_lossy(&build_child.stderr)
    );
    assert!(child_bin.is_file());

    let runner_src = tmp.join("runner.tk");
    let child_path_str = child_bin.to_str().unwrap();
    fs::write(
        &runner_src,
        format!(
            "fn is_none_i32(x: i32?): bool {{\n\
             \tlet _ = x else {{ return true }}\n\
             \treturn false\n\
             }}\n\
             fn main(): i32 {{\n\
             \tlet mut args: text[] = array_new()\n\
             \tif !array_push(args, \"hello\") {{ return 1 }}\n\
             \tlet r1 = process_run(\"{child_path_str}\", args) else {{ return 3 }}\n\
             \tif r1 != 42 {{ return 2 }}\n\
             \tlet empty: text[] = array_new()\n\
             \tlet r2 = process_run(\"{child_path_str}\", empty) else {{ return 5 }}\n\
             \tif r2 != 10 {{ return 4 }}\n\
             \tif !is_none_i32(process_run(\"/nonexistent_tick_binary_xyz\", empty)) {{ return 6 }}\n\
             \tif !is_none_i32(process_run(\"\", empty)) {{ return 7 }}\n\
             \tlet mut nul_bytes = zero_bytes(4)\n\
             \tbuffer_set(nul_bytes, 0, 97)\n\
             \tbuffer_set(nul_bytes, 1, 0)\n\
             \tbuffer_set(nul_bytes, 2, 98)\n\
             \tbuffer_set(nul_bytes, 3, 99)\n\
             \tlet bad = text_from_utf8(nul_bytes) else {{ return 10 }}\n\
             \tif !is_none_i32(process_run(bad, empty)) {{ return 8 }}\n\
             \tlet mut bad_args: text[] = array_new()\n\
             \tif !array_push(bad_args, bad) {{ return 11 }}\n\
             \tif !is_none_i32(process_run(\"/bin/true\", bad_args)) {{ return 9 }}\n\
             \treturn 0\n\
             }}\n"
        ),
    )
    .unwrap();
    let runner_bin = tmp.join("runner");
    let build_runner = tick(&tmp.0)
        .args(["build", "runner.tk", "--backend", "native", "-o", "runner"])
        .output()
        .unwrap();
    assert!(
        build_runner.status.success(),
        "{}",
        String::from_utf8_lossy(&build_runner.stderr)
    );
    let out = Command::new(&runner_bin).output().unwrap();
    assert!(
        out.status.success(),
        "runner exited with {:?}, stderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
}
