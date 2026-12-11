#![cfg(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static SERIAL: AtomicUsize = AtomicUsize::new(0);

struct Scratch(PathBuf);

impl Scratch {
    fn new(source: &str) -> Self {
        let pid = std::process::id();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("tick-beta2-{pid}-{}-{serial}", now.as_nanos()));
        fs::create_dir(&path).unwrap();
        fs::write(path.join("main.tk"), source).unwrap();
        Self(path)
    }

    fn build_command(&self, name: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_tick"));
        command
            .current_dir(&self.0)
            .args(["build", "main.tk", "-o", name]);
        command
    }

    fn build(&self, name: &str, options: &[&str]) -> PathBuf {
        let result = self.build_command(name).args(options).output().unwrap();
        assert!(
            result.status.success(),
            "build {name} {options:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_run(executable: &Path, code: i32, stdout: &[u8]) {
    assert_run_with_input(executable, code, stdout, &[]);
}

fn run_with_input(command: &mut Command, input: &[u8]) -> Output {
    command.env("LC_ALL", "C");
    if input.is_empty() {
        return command.output().unwrap();
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn assert_run_with_input(executable: &Path, code: i32, stdout: &[u8], stdin: &[u8]) {
    let result = run_with_input(&mut Command::new(executable), stdin);
    assert_eq!(
        result.status.code(),
        Some(code),
        "{}: {result:?}",
        executable.display()
    );
    assert_eq!(
        result.stdout,
        stdout,
        "{} printed {:?}",
        executable.display(),
        String::from_utf8_lossy(&result.stdout)
    );
    assert!(result.stderr.is_empty(), "{result:?}");
}

const MIXED: &str = r#"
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
"#;

const MIXED_OUTPUT: &[u8] = b"-128|1.25|255|-2.5|-32768|65535|-2147483648|4294967295|-9223372036854775808|3.75|4.5|-5.125|6.25|7.5|8.75|9.125|18446744073709551615\n\
    -0.5|1.5|2.5|3.5|4.5|5.5|6.5|7.5|-8.5|31337\n\
    -8.5\n";

const VALUES: &str = r#"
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

fn plus32(x: f32, y: f32): f32 = x + y
fn plus64(x: f64, y: f64): f64 = x + y

fn limits(lo: i64, hi: u64) {
    print(lo >> 63)
    print(hi >> 63)
    print(lo / 3)
    print(hi % 10)
}

fn main() {
    print(text_tail(1, 2, 3, 4, 5, "λ\0first", "second", true))
    print(text_tail(6, 7, 8, 9, 10, "λ\0first", "second", false))
    show_text(optional_text(11, 12, 13, 14, 15, some("λ\0payload"), 16))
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
"#;

const VALUES_OUTPUT: &str = "1|2|3|4|5\nλ\0first\n\
    6|7|8|9|10\nsecond\n\
    11|12|13|14|15|16\n[λ\0payload]\n\
    17|18|19|20|21|22\n[]\n\
    23|24|25|26|27|28\nmissing text\n\
    29|30|31|32|33|34\n18446744073709551615\n\
    35|36|37|38|39|40\n0\n\
    41|42|43|44|45|46\nmissing number\n\
    1\n40320\ntrue\ntrue\n-1\n1\n-3074457345618258602\n5\n";

fn assert_x86_64_elf(executable: &Path) {
    let data = fs::read(executable).unwrap();
    assert!(data.starts_with(b"\x7fELF\x02\x01\x01"));
    assert_eq!(u16::from_le_bytes([data[18], data[19]]), 62); // EM_X86_64
}

fn inspect_stack_segment(executable: &Path) {
    let result = match Command::new("readelf")
        .env("LC_ALL", "C")
        .args(["--wide", "--program-headers"])
        .arg(executable)
        .output()
    {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        result => result.unwrap(),
    };
    assert!(result.status.success(), "{result:?}");
    let headers = String::from_utf8_lossy(&result.stdout);
    let stack = headers
        .lines()
        .find(|line| line.trim_start().starts_with("GNU_STACK "))
        .expect("missing GNU_STACK program header");
    assert!(
        !stack
            .split_whitespace()
            .skip(6)
            .any(|word| word.contains('E')),
        "{stack}"
    );
}

#[test]
fn default_backend_runs_mixed_and_exhausted_argument_banks() {
    let scratch = Scratch::new(MIXED);
    // mixed overflows the integer bank while SSE registers remain available.
    // float_first overflows the SSE bank before passing its first integer.
    let debug = scratch.build("default-debug", &[]);
    assert_x86_64_elf(&debug);
    inspect_stack_segment(&debug);
    assert_run(&debug, 23, MIXED_OUTPUT);

    let release = scratch.build("default-release", &["--release"]);
    assert_run(&release, 23, MIXED_OUTPUT);
}

#[test]
fn native_backend_preserves_compound_values_recursion_and_scalar_widths() {
    let scratch = Scratch::new(VALUES);
    for (name, profile) in [("native-debug", "debug"), ("native-release", "release")] {
        let executable = scratch.build(name, &["--backend", "native", "--profile", profile]);
        assert_run(&executable, 0, VALUES_OUTPUT.as_bytes());
    }
}

#[test]
fn cpu_levels_build_independently_of_host_support() {
    let scratch = Scratch::new(VALUES);
    let mut baseline = None;
    for cpu in [
        "generic",
        "native",
        "x86-64-v1",
        "x86-64-v2",
        "x86-64-v3",
        "x86-64-v4",
        "znver3",
    ] {
        let executable = scratch.build(cpu, &["--backend", "native", "--cpu", cpu]);
        assert_x86_64_elf(&executable);
        let bytes = fs::read(&executable).unwrap();
        let baseline = baseline.get_or_insert_with(|| bytes.clone());
        match cpu {
            "generic" | "x86-64-v1" | "x86-64-v2" => assert_eq!(baseline, &bytes, "{cpu}"),
            "x86-64-v3" | "x86-64-v4" | "znver3" => assert_ne!(baseline, &bytes, "{cpu}"),
            _ => assert_run(&executable, 0, VALUES_OUTPUT.as_bytes()),
        }
    }
    assert_run(&scratch.0.join("x86-64-v1"), 0, VALUES_OUTPUT.as_bytes());

    let result = scratch
        .build_command("v4")
        .args(["--backend", "native", "--cpu", "not-a-cpu"])
        .output()
        .unwrap();
    assert!(!result.status.success(), "{result:?}");
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        error.contains("unsupported CPU") && error.contains("not-a-cpu"),
        "{error}"
    );
    assert!(!scratch.0.join("v4").exists());
}

#[test]
fn simd_shift_and_andn_ceiling_and_equivalence() {
    let scratch = Scratch::new(
        r#"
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
    "#,
    );
    let baseline = scratch.build("baseline", &[]);
    let v2 = scratch.build("v2", &["--cpu", "x86-64-v2", "--simd"]);
    let v4 = scratch.build("v4", &["--cpu", "x86-64-v4", "--simd"]);
    let native = scratch.build("native", &["--cpu", "native"]);
    let has = |path: &Path, needle: &[u8]| {
        fs::read(path)
            .unwrap()
            .windows(needle.len())
            .any(|x| x == needle)
    };
    let sse = &[0x66, 0x0f, 0x38, 0x40, 0xc1];
    let evex = &[0x62, 0xf2, 0xfd, 0x08, 0x40, 0xc1];
    assert!(!has(&baseline, sse));
    assert!(has(&v2, sse) && !has(&v2, evex));
    assert!(has(&v4, sse) && has(&v4, evex));
    let expected = b"-28|16|-27|9\n7\n-2\n1125899906842624\n";
    assert_run(&baseline, 0, expected);
    assert_run(&native, 0, expected);
    if std::is_x86_feature_detected!("sse4.1") {
        assert_run(&v2, 0, expected);
    }
    // Never execute the v4 binary as part of this test.
    let result = scratch
        .build_command("unsupported")
        .arg("--simd")
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("requires SSE4.1"));
}

#[test]
fn tail_recursion_and_forwarded_return_are_independent() {
    let scratch = Scratch::new(
        r#"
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
    "#,
    );
    let result = scratch
        .build_command("optimized")
        .args(["--tail-call", "--memory-opt", "--explain-opt"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let report = String::from_utf8_lossy(&result.stderr);
    assert!(
        report.contains("--tail-call (selection): 1 transformations"),
        "{report}"
    );
    assert!(
        report.contains("--memory-opt (selection): 1 transformations"),
        "{report}"
    );
    assert!(!report.contains("--const-fold"));
    assert_run(
        &scratch.0.join("optimized"),
        0,
        "23\nλ\0destination\n".as_bytes(),
    );
}

fn cross_run(
    target: &str,
    linker: &std::ffi::OsStr,
    runner: &std::ffi::OsStr,
    source: &str,
    code: i32,
    expected: &[u8],
    input: &[u8],
) {
    let scratch = Scratch::new(source);
    let win = target.contains("windows");
    let narrow = target.starts_with("i686");
    let name = if win { "test.exe" } else { "test" };
    let mut command = scratch.build_command(name);
    command.args([
        "--target",
        target,
        "--memory-opt",
        "--tail-call",
        "--fast-div",
    ]);
    if target.starts_with("aarch64") {
        command.arg("--simd");
    }
    let built = command.env("TICK_LINKER", linker).output().unwrap();
    assert!(built.status.success(), "{built:?}");
    let path = scratch.0.join(name);
    let bytes = fs::read(&path).unwrap();
    if win {
        let pe = u32::from_le_bytes(bytes[60..64].try_into().unwrap()) as usize;
        assert_eq!(
            &bytes[pe..pe + 6],
            if narrow {
                b"PE\0\0\x4c\x01"
            } else {
                b"PE\0\0\x64\x86"
            }
        );
        assert_eq!(bytes[pe + 24..pe + 26], [11, if narrow { 1 } else { 2 }]);
        assert_ne!(bytes[pe + 95] & 1, 0); // NX_COMPAT
    } else {
        assert_eq!(
            &bytes[..7],
            if narrow {
                b"\x7fELF\x01\x01\x01"
            } else {
                b"\x7fELF\x02\x01\x01"
            }
        );
        assert_eq!(bytes[18..20], [if narrow { 3 } else { 183 }, 0]);
        inspect_stack_segment(&path);
    }
    let result = run_with_input(Command::new(runner).arg(path), input);
    assert_eq!(result.status.code(), Some(code), "{result:?}");
    assert_eq!(result.stdout, expected, "{result:?}");
}

const TEXT_BYTES: &str = r#"
fn source(): text {
    print("source")
    return "é\0"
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
fn lookup(input: text, i: usize): u8? = text_byte(input, i)
fn main() {
    print(text_len("é\0") | 0)
    show(text_byte(source(), index()))
    show(lookup("é\0", 0))
    show(lookup("é\0", 2))
    show(lookup("é\0", 3))
    show(lookup("", 0))
    let mut biggest: usize = 0
    biggest = ~biggest
    show(lookup("é\0", biggest))
    let unused = text_byte(source(), index())
}
"#;
const TEXT_BYTES_OUTPUT: &[u8] =
    b"3\nsource\nindex\n169\n195\n0\nnone\nnone\nnone\nsource\nindex\n";

#[test]
fn beta4_checked_text_and_lexer_fragment() {
    let scratch = Scratch::new(TEXT_BYTES);
    for profile in ["debug", "release"] {
        let exe = scratch.build(profile, &["--profile", profile]);
        assert_run(&exe, 0, TEXT_BYTES_OUTPUT);
    }
    #[cfg(feature = "cranelift-reference")]
    {
        let exe = scratch.build("reference", &["--backend", "cranelift"]);
        assert_run(&exe, 0, TEXT_BYTES_OUTPUT);
    }

    let probe = include_str!("../bootstrap/lexer_probe.tk").replace(
        "fn main() {",
        "fn text_len(): i32 = 42\nfn main() {\n    print(text_len())",
    );
    let scratch = Scratch::new(&probe);
    fs::write(
        scratch.0.join("numeric_digits.tk"),
        include_str!("../bootstrap/numeric_digits.tk"),
    )
    .unwrap();
    let exe = scratch.build("probe", &["--release"]);
    assert_run(&exe, 0, b"42\n6\n5\n2\n-\n-\n-\n1\n");
}

const FILE_IO: &str = r#"
fn copy_text(mut dst: u8[160], source: text): usize {
    let len: usize = text_len(source)
    for i in 0..len {
        let b = text_byte(source, i) else { return i }
        if !buffer_set(dst, i, b) { return i }
    }
    if !buffer_set(dst, len, 0) { return len }
    return len
}
fn open_absent(path: u8[160]): bool {
    let fd = file_open(path, false) else { return true }
    if !file_close(fd) { return false }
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
    if !buffer_set(out, 0, 65) { return 2 }
    if !buffer_set(out, 1, 66) { return 3 }
    if !buffer_set(out, 2, 67) { return 4 }
    let written = file_write(fd, out) else { return 5 }
    if written != 3 { return 6 }
    let mut huge: usize = 0
    huge = ~huge
    if !rejects_write(fd, out, huge, 2) { return 19 }
    if !rejects_write(fd, out, 1, huge) { return 20 }
    if !rejects_write(fd, out, 4, 0) { return 21 }
    if !rejects_write(fd, out, 2, 2) { return 22 }
    let empty = write_tail(fd, out, 3, 0) else { return 23 }
    if empty != 0 { return 24 }
    let tail = write_tail(fd, out, 1, 2) else { return 25 }
    if tail != 2 { return 26 }
    if !file_close(fd) { return 7 }
    let reader = file_open(path, false) else { return 8 }
    let mut back = zero_bytes(3)
    let got = file_read(reader, back) else { return 9 }
    if got != 3 { return 10 }
    let mut partial = zero_bytes(4)
    if !buffer_set(partial, 0, 111) || !buffer_set(partial, 3, 112) { return 27 }
    let short = read_tail(reader, partial) else { return 28 }
    if short != 2 { return 29 }
    let first = buffer_byte(partial, 0) else { return 30 }
    let second = buffer_byte(partial, 1) else { return 31 }
    let third = buffer_byte(partial, 2) else { return 32 }
    let fourth = buffer_byte(partial, 3) else { return 33 }
    if first != 111 || second != 66 || third != 67 || fourth != 112 { return 34 }
    let eof: usize[0..1] = file_read(reader, back, 1, 1) else { return 11 }
    if eof != 0 { return 12 }
    if !file_close(reader) { return 13 }
    if !write_bytes(back) { return 14 }
    let mut unterminated = zero_bytes(160)
    let copied = copy_text(unterminated, "PATH_PLACEHOLDER")
    if copied == 0 || !buffer_set(unterminated, 159, 65) { return 15 }
    if !open_absent(unterminated) { return 16 }
    let mut missing = zero_bytes(160)
    let missing_len = copy_text(missing, "MISSING_PLACEHOLDER")
    if missing_len == 0 || !open_absent(missing) { return 17 }
    if length == 0 { return 18 }
    return 0
}
"#;

fn file_io_source(target: &str) -> (String, PathBuf) {
    let name = format!("tick-file-io-{}.bin", target.replace(['-', '.'], "_"));
    let path = std::env::temp_dir().join(name);
    let _ = fs::remove_file(&path);
    let shown = if target.contains("windows") {
        format!("Z:{}", path.display())
    } else {
        path.display().to_string()
    };
    let source = FILE_IO
        .replace("PATH_PLACEHOLDER", &shown)
        .replace("MISSING_PLACEHOLDER", &format!("{shown}.missing"));
    (source, path)
}

#[test]
fn checked_file_io() {
    let (source, path) = file_io_source("native");
    let scratch = Scratch::new(&source);
    for profile in ["debug", "release"] {
        let exe = scratch.build(profile, &["--profile", profile]);
        assert_run(&exe, 0, b"ABC");
        assert_eq!(fs::read(&path).unwrap(), b"ABCBC");
    }
    #[cfg(feature = "cranelift-reference")]
    {
        let exe = scratch.build("reference", &["--backend", "cranelift"]);
        assert_run(&exe, 0, b"ABC");
        assert_eq!(fs::read(&path).unwrap(), b"ABCBC");
    }
    let _ = fs::remove_file(&path);
    for source in [
        "fn main() { let b = zero_bytes(8)\n let fd = file_open(b, false) else { return }\n let n = file_read(fd, b) }",
        "fn main() { let b = zero_bytes(8)\n let fd = file_open(1, true) }",
        "fn main() { let b = zero_bytes(8)\n let n = file_write(1, 7) }",
        "fn main() { let b = zero_bytes(8)\n let n = file_write(1, b, 1) }",
        "fn main() { let mut b = zero_bytes(8)\n let n = file_read(1, b, true, 1) }",
        "fn main() { let ok = file_close(\"x\") }",
        "fn main() { let b = zero_bytes(8)\n let fd = file_open(b, 1) }",
    ] {
        let invalid = Scratch::new(source);
        let error = invalid.build_command("invalid").output().unwrap();
        assert!(!error.status.success(), "accepted {source}");
        assert!(
            String::from_utf8_lossy(&error.stderr).contains("error[E"),
            "{error:?}"
        );
    }
}

#[test]
fn bootstrap_binary_stream() {
    let scratch = Scratch::new(
        r#"use module(binary_stream)
fn main(): i32 {
    let mut path = zero_bytes(2)
    if !buffer_set(path, 0, 105) { return 1 }
    let input = file_open(path, false) else { return 2 }
    if !buffer_set(path, 0, 111) { return 3 }
    let output = file_open(path, true) else { return 4 }
    let copied = binary_stream::copy(input, output)
    let closed_input = file_close(input)
    let closed_output = file_close(output)
    return if copied && closed_input && closed_output { 0 } else { 5 }
}
"#,
    );
    fs::write(
        scratch.0.join("binary_stream.tk"),
        include_str!("../bootstrap/binary_stream.tk"),
    )
    .unwrap();
    let exe = scratch.build("copy", &["--release"]);
    for bytes in [
        Vec::new(),
        (0u8..=255).cycle().take(8193).collect::<Vec<_>>(),
    ] {
        fs::write(scratch.0.join("i"), &bytes).unwrap();
        let out = Command::new(&exe).current_dir(&scratch.0).output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert_eq!(fs::read(scratch.0.join("o")).unwrap(), bytes);
    }
}

const BYTE_BUFFERS: &str = r#"
fn index(): usize {
    print("index")
    return 1
}
fn byte(): u8 {
    print("byte")
    return 255
}
fn fill(mut out: u8[3], value: u8) {
    if !buffer_set(out, 2, value) { print("fill failed") }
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
            if !buffer_set(page, 6, 99) { return 6 }
        }
        if !write_bytes(data) { return 7 }
        let mut input = zero_bytes(4)
        let len: usize[0..4] = read_bytes(input) else { return 9 }
        if len != 3 { return 10 }
        let eof = read_bytes(input) else { return 11 }
        if eof != 0 { return 12 }
        if !write_bytes(input) { return 13 }
        return 0
    }
    return 8
}
"#;
const BYTE_BUFFERS_INPUT: &[u8] = b"\xff\r\n";
const BYTE_BUFFERS_OUTPUT: &[u8] = b"index\nbyte\nbyte\n255\n42\n77\n\0\xffM\xff\r\n\0";

#[test]
fn checked_byte_buffers() {
    let scratch = Scratch::new(BYTE_BUFFERS);
    for profile in ["debug", "release"] {
        let exe = scratch.build(profile, &["--profile", profile]);
        assert_run_with_input(&exe, 0, BYTE_BUFFERS_OUTPUT, BYTE_BUFFERS_INPUT);
    }
    #[cfg(feature = "cranelift-reference")]
    {
        let exe = scratch.build("reference", &["--backend", "cranelift"]);
        assert_run_with_input(&exe, 0, BYTE_BUFFERS_OUTPUT, BYTE_BUFFERS_INPUT);
    }
    for source in [
        "fn main() { let b = zero_bytes(0) }",
        "fn main() { let b = zero_bytes(4097) }",
        "fn main() { let a = zero_bytes(4096)\n let b = zero_bytes(1) }",
        "fn main() { let b = zero_bytes(8)\n buffer_set(b, 0, 2) }",
        "fn main() { let b = zero_bytes(8)\n let n = read_bytes(b) }",
        "fn main() { let b = zero_bytes(8)\n let a = b }",
        "fn main() { let mut b = zero_bytes(8)\n b = zero_bytes(8) }",
        "fn main() { let b = zero_bytes(8)\n print(\"{b}\") }",
        "fn f(a: usize) {}\nfn main() { let b = zero_bytes(8)\n f(b) }",
        "fn f(a: u8[8]) {}\nfn main() { let b = zero_bytes(7)\n f(b) }",
        "fn f(mut a: u8[8], b: u8[8]) {}\nfn main() { let mut x = zero_bytes(8)\n f(x, x) }",
        "fn f(mut a: u8[8]) {}\nfn main() { let x = zero_bytes(8)\n f(x) }",
        "fn f(mut a: u8[8]) {}\nfn main() { let mut x = zero_bytes(8)\n let len = buffer_len(a) }",
        "fn f(mut a: u8[8]) {}\nfn main() { let mut x = zero_bytes(8)\n f(mut x) }",
        "fn f(a: mut usize) {}\nfn main() { }",
    ] {
        let invalid = Scratch::new(source);
        let error = invalid.build_command("invalid").output().unwrap();
        assert!(!error.status.success(), "accepted {source}");
        assert!(
            String::from_utf8_lossy(&error.stderr).contains("error[E"),
            "{error:?}"
        );
    }
}

#[test]
fn tick_object_headers_match_native_writers() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = Scratch::new("fn main(): i32 = 0");
    let driver = scratch.0.join("capture");
    fs::write(
        &driver,
        "#!/bin/sh\nfirst=$1\nfor last do :; done\ncp \"$first\" \"$last\"\n",
    )
    .unwrap();
    fs::set_permissions(&driver, fs::Permissions::from_mode(0o700)).unwrap();
    for (module, source) in [
        ("elf32_header", include_str!("../bootstrap/elf32_header.tk")),
        ("elf64_header", include_str!("../bootstrap/elf64_header.tk")),
        ("coff_header", include_str!("../bootstrap/coff_header.tk")),
    ] {
        fs::write(scratch.0.join(format!("{module}.tk")), source).unwrap();
    }
    for (target, arm, narrow) in [
        ("x86_64-linux-gnu", false, false),
        ("aarch64-linux-gnu", true, false),
        ("i686-linux-gnu", false, true),
        ("x86_64-pc-windows-gnu", false, false),
        ("i686-pc-windows-gnu", false, true),
    ] {
        fs::write(
            scratch.0.join("main.tk"),
            FILE_IO
                .replace("PATH_PLACEHOLDER", "fixture.bin")
                .replace("MISSING_PLACEHOLDER", "fixture.bin.missing"),
        )
        .unwrap();
        let fixture = format!("{target}.o");
        let result = scratch
            .build_command(&fixture)
            .args(["--target", target])
            .env("TICK_LINKER", &driver)
            .env_remove("TICK_SYSROOT")
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        let object = fs::read(scratch.0.join(fixture)).unwrap();
        let (module, args, len) = if target.contains("windows") {
            let table = u32::from_le_bytes(object[8..12].try_into().unwrap());
            let count = u32::from_le_bytes(object[12..16].try_into().unwrap());
            ("coff_header", format!("{narrow}, {table}, {count}"), 20)
        } else if narrow {
            let shoff = u32::from_le_bytes(object[32..36].try_into().unwrap());
            ("elf32_header", format!("{shoff}"), 52)
        } else {
            let shoff = u64::from_le_bytes(object[40..48].try_into().unwrap());
            ("elf64_header", format!("{arm}, {shoff}"), 64)
        };
        fs::write(scratch.0.join("main.tk"), format!(
            "use module({module})\nfn main(): i32 {{ return if {module}::write({args}) {{ 0 }} else {{ 1 }} }}\n",
        )).unwrap();
        assert_run(
            &scratch.build(&format!("emit-{target}"), &["--release"]),
            0,
            &object[..len],
        );
    }
}

fn verify_cross(target: &str, env_prefix: &str) {
    let Some(linker) = std::env::var_os(format!("{env_prefix}_LINKER")) else {
        return;
    };
    let runner = std::env::var_os(format!("{env_prefix}_RUNNER"))
        .expect("set the runner for cross execution");
    cross_run(
        target,
        &linker,
        &runner,
        TEXT_BYTES,
        0,
        TEXT_BYTES_OUTPUT,
        &[],
    );
    cross_run(
        target,
        &linker,
        &runner,
        BYTE_BUFFERS,
        0,
        BYTE_BUFFERS_OUTPUT,
        BYTE_BUFFERS_INPUT,
    );
    let (file_source, file_path) = file_io_source(target);
    cross_run(target, &linker, &runner, &file_source, 0, b"ABC", &[]);
    let _ = fs::remove_file(&file_path);
    if target.starts_with("i686") {
        cross_run(target, &linker, &runner, NARROW, 37, NARROW_OUTPUT, &[]);
    } else {
        for (source, code, expected) in [
            (MIXED, 23, MIXED_OUTPUT),
            (VALUES, 0, VALUES_OUTPUT.as_bytes()),
        ] {
            cross_run(target, &linker, &runner, source, code, expected, &[]);
        }
    }
    if target.starts_with("aarch64") {
        cross_run(
            target,
            &linker,
            &runner,
            r#"
            fn pair(a: i32[-100..100], b: i32[-100..100], c: i32[-100..100]): i32 {
                let x = a * b
                let y = b * c
                return x - y
            }
            fn main() { print(pair(9, -2, -7)) }
        "#,
            0,
            b"-32\n",
            &[],
        );
    }
    let mut source = String::from("fn main() {\n");
    for i in 0..1100 {
        use std::fmt::Write;
        writeln!(&mut source, "let item{i} = {i}").unwrap();
    }
    source.push_str("print(item1099)\n}\n");
    cross_run(target, &linker, &runner, &source, 0, b"1099\n", &[]);
}

#[test]
fn cross_link_and_run_aarch64_when_configured() {
    verify_cross("aarch64-linux-gnu", "TICK_TEST_AARCH64");
}

#[test]
fn cross_link_and_run_win64_when_configured() {
    verify_cross("x86_64-pc-windows-gnu", "TICK_TEST_WIN64");
}

const NARROW: &str = r#"
fn rotate(n: u16[0..60000], a: u8, b: u8): u8 {
    if n == 0 { return a }
    return rotate(n - 1, b, a)
}
fn pass(v: text?, a: isize, b: usize, f: f32, g: f32): text? {
    print("{a}|{b}|{f}|{g}")
    return v
}
fn go(v: text?): text? { return pass(v, -2147483648, 4294967295, -0.0, 1.25) }
fn ratio(a: f32, b: f32): f32 = a / b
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
    let h = go(some("λ\0i686")) else { return 1 }
    print(h)
    print(rotate(59999, 7, 19))
    let x: f32 = 0.0
    let y = ratio(x, x)
    print(y != y)
    return 37
}
"#;
const NARROW_OUTPUT: &[u8] = b"429496729\n5\n-715827882\noverflow\n-2147483648|4294967295|-0|1.25\n\xce\xbb\0i686\n19\ntrue\n";

#[test]
fn cross_link_and_run_i686_when_configured() {
    verify_cross("i686-linux-gnu", "TICK_TEST_I686");
    verify_cross("i686-pc-windows-gnu", "TICK_TEST_WIN32");
}

#[test]
fn i686_reports_unsupported_widths_without_invoking_linker() {
    for source in ["let x: f64 = 0.0", "let x: u64 = 1", "let x: i64? = none"] {
        let scratch = Scratch::new(source);
        let result = scratch
            .build_command("bad")
            .args(["--target", "i686-linux-gnu", "--dce"])
            .env("TICK_LINKER", "/nonexistent/tick-linker")
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains("E_TARGET_TYPE"),
            "{result:?}"
        );
    }
}

#[test]
fn manifest_sccp_fast_div_and_negative_diagnostics() {
    let scratch = Scratch::new(
        r#"
        fn demo(flag: bool, x: u64) {
            let mut n = 0
            if flag { n = 5 } else { n = 5 }
            print(n)
            for i in 0..4 { print(i) }
            print(x / 10)
            print(x % 10)
        }
        fn main() { demo(false, 18446744073709551615) }
    "#,
    );
    fs::write(
        scratch.0.join("project.tkc"),
        r#"
        project: { name: "passes", entry: "main.tk" }
        optimizations: { sccp: true, "fast-div": true, "explain-opt": true }
    "#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_tick"))
        .current_dir(&scratch.0)
        .args(["build", "-o", "optimized"])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let report = String::from_utf8_lossy(&result.stderr);
    assert!(
        report.contains("--sccp (IR):") && !report.contains("--sccp (IR): no eligible"),
        "{report}"
    );
    assert!(
        report.contains("--fast-div (selection): 2 transformations"),
        "{report}"
    );
    assert!(!report.contains("--dce"));
    assert_run(
        &scratch.0.join("optimized"),
        0,
        b"5\n0\n1\n2\n3\n1844674407370955161\n5\n",
    );
    let conflict = scratch
        .build_command("reference")
        .args(["--fast-div", "--backend", "cranelift"])
        .output()
        .unwrap();
    assert!(!conflict.status.success());
    assert!(String::from_utf8_lossy(&conflict.stderr).contains("incompatible"));
}

#[test]
fn stage_zero_builds_and_runs_ported_encoding_fields() {
    use std::fmt::Write;
    let scratch = Scratch::new(include_str!("../bootstrap/x86_probe.tk"));
    fs::write(
        scratch.0.join("x86_fields.tk"),
        include_str!("../bootstrap/x86_fields.tk"),
    )
    .unwrap();
    let exe = scratch.build("probe", &["--release"]);
    let mut expected = String::new();
    for reg in 0..16 {
        for rm in 0..16 {
            let ext = (reg / 8) * 4 + rm / 8;
            if ext == 0 {
                writeln!(expected, "-").unwrap();
            } else {
                writeln!(expected, "{}", 64 + ext).unwrap();
            }
            writeln!(expected, "{}\n{}\n{}", 64 + ext, 72 + ext, 72 + ext).unwrap();
            for mode in 0..4 {
                writeln!(expected, "{}", mode * 64 + (reg % 8) * 8 + rm % 8).unwrap();
            }
        }
        writeln!(expected, "{}", if reg % 8 == 4 { "36" } else { "-" }).unwrap();
        writeln!(expected, "2\n1\n{}\n1\n2", usize::from(reg % 8 == 5)).unwrap();
    }
    assert_run(&exe, 0, expected.as_bytes());
}

const NUMERICS: &str = r#"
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
fn bits(a: u8[1..7], b: u8[0..8]): u8[1..15] = a | b
fn scaled(a: i32[-16..16]): i32 = (a * 8) + 0
fn deep(x: u8[0..1]): u8 = x + (x + (x + (x + (x + x))))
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
    let skip_and = false && marker()
    let skip_or = true || marker()
    print("{skip_and}{skip_or}")
    print(true && marker())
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
"#;
const NUMERICS_OUTPUT: &[u8] = b"falsetruefalsefalsefalsefalse\nfalsetruefalsefalsefalsefalse\n-0-0\nfalsetrue\ncalled\ntrue\nsmall overflow\n-126\nbad divisor\nbad divisor\n-6\nwide overflow\n18446744073709551615\nkept\n13-7261\n";

#[test]
fn checked_boundaries_nan_short_circuit_and_spilling() {
    let scratch = Scratch::new(NUMERICS);
    for profile in ["debug", "release"] {
        let exe = scratch.build(profile, &["--profile", profile]);
        assert_run(&exe, 0, NUMERICS_OUTPUT);
        let data = fs::read(exe).unwrap();
        let marker = b"unique uncalled payload :: 22c1e2";
        assert_eq!(
            data.windows(marker.len()).any(|w| w == marker),
            profile == "debug"
        );
    }
}

#[test]
fn ownership_requiring_syntax_still_fails_closed() {
    for source in [
        "fn main() { let value = 1\n let reference = &value\n print(reference) }\n",
        "fn main() { let values = [1, 2]\n print(values) }\n",
        "struct Owner { value: Owner }\nfn main() {}\n",
    ] {
        assert!(tick::check(source).is_err(), "unsupported: {source}");
    }
}

#[cfg(not(feature = "cranelift-reference"))]
#[test]
fn reference_backend_requires_its_feature() {
    let scratch = Scratch::new(MIXED);
    let result = scratch
        .build_command("reference")
        .args(["--backend", "cranelift"])
        .output()
        .unwrap();
    assert!(!result.status.success(), "{result:?}");
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.contains("cranelift-reference"), "{error}");
    assert!(!scratch.0.join("reference").exists());
}

#[cfg(feature = "cranelift-reference")]
#[test]
fn reference_backend_matches_native() {
    for (source, code, stdout) in [
        (MIXED, 23, MIXED_OUTPUT),
        (VALUES, 0, VALUES_OUTPUT.as_bytes()),
        (NUMERICS, 0, NUMERICS_OUTPUT),
    ] {
        let scratch = Scratch::new(source);
        for profile in ["debug", "release"] {
            let native = scratch.build(
                &format!("native-{profile}"),
                &["--backend", "native", "--profile", profile],
            );
            let reference = scratch.build(
                &format!("reference-{profile}"),
                &["--backend", "cranelift", "--profile", profile],
            );
            assert_run(&native, code, stdout);
            assert_run(&reference, code, stdout);
        }
    }
}
