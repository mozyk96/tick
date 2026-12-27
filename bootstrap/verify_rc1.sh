#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
c=$(realpath "$1")
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export TICK_STDLIB=$PWD/stdlib
python3 bootstrap/generate_sha256.py | cmp - bootstrap/sha256.tk
for fixture in generic workers; do
    src="bootstrap/${fixture}_conformance.tk"
    "$c" run "$src" --memory-opt --bounds-opt --copy-prop
    TICK_WIN64_LINKER="$WIN_CC" "$c" build "$src" --release --target x86_64-pc-windows-gnu -o "$d/$fixture.exe"
    timeout 30 "$WINE" "$d/$fixture.exe"
done
for target in i686-unknown-linux-gnu i686-pc-windows-gnu aarch64-unknown-linux-gnu; do
    "$c" emit-object examples/hello.tk "$d/$target.o" --target "$target"
    file "$d/$target.o"
done
cat > "$d/negative.tk" <<'TK'
fn duplicate<T>(a: ref mut T[], b: ref T[]) {}
fn main() {
    let mut items: i32[] = array_new()
    duplicate<i32>(items, items)
}
TK
reject() {
    if "$c" check "$d/negative.tk" > "$d/error"; then exit 1; fi
    grep -F "error[$1]" "$d/error"
}
reject E223
printf 'fn f<T>(n: T): T { return n }\nprint(f<i32, u8>(1))\n' > "$d/negative.tk"
reject E_GENERIC
printf 'fn count<T>(): i32 { return 42 }\nprint(count<Nonesuch>())\n' > "$d/negative.tk"
reject E_GENERIC
printf 'struct Box<T> { value: T }\nlet x = Box<u8>(256)\n' > "$d/negative.tk"
if "$c" check "$d/negative.tk"; then exit 1; fi
printf 'struct A { x: i32 }\nfn f(n: i32) {}\nlet a = A(1)\na.f()\n' > "$d/negative.tk"
reject E_METHOD
printf 'public struct A { x: i32 }\nfn f(a: A) {}\n' > "$d/a.tk"
printf 'use project.a\nlet value = a.A(1)\nvalue.f()\n' > "$d/negative.tk"
reject E_MODULE_PRIVATE
bootstrap/verify_source_packages.sh "$c"
bootstrap/verify_smart_build.sh "$c"
