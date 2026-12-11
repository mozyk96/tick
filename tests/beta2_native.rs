#![cfg(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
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
    let result = Command::new(executable)
        .env("LC_ALL", "C")
        .output()
        .unwrap();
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
    for cpu in ["generic", "native", "x86-64-v1", "x86-64-v2", "x86-64-v3"] {
        let executable = scratch.build(cpu, &["--backend", "native", "--cpu", cpu]);
        assert_x86_64_elf(&executable);
        let bytes = fs::read(&executable).unwrap();
        assert_eq!(
            baseline.get_or_insert_with(|| bytes.clone()),
            &bytes,
            "{cpu}"
        );
    }
    assert_run(&scratch.0.join("x86-64-v1"), 0, VALUES_OUTPUT.as_bytes());

    let result = scratch
        .build_command("v4")
        .args(["--backend", "native", "--cpu", "x86-64-v4"])
        .output()
        .unwrap();
    assert!(!result.status.success(), "{result:?}");
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(
        error.contains("unsupported CPU") && error.contains("x86-64-v4"),
        "{error}"
    );
    assert!(!scratch.0.join("v4").exists());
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
        "struct Owner { value: i32 }\nfn main() {}\n",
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
