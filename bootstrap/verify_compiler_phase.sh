#!/bin/sh
# Focused self-hosted Linux checks. Pass an existing compiler as argument 1.
set -eu
c=$(realpath "$1")
cd "$(dirname "$0")/.."
python3 bootstrap/generate_utf8_runtime.py | cmp - bootstrap/utf8_runtime_source.tk
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
opts="--sccp --const-fold --math-opt --dce --prune-functions --tail-call --memory-opt --fast-div --simd --copy-prop --bounds-opt --lto --whole-program"
fixture=bootstrap/optimization_conformance.tk
"$c" build "$fixture" -o "$d/plain"
"$d/plain" > "$d/expected"
for flag in $opts; do
    "$c" build "$fixture" "$flag" -o "$d/$flag"
    "$d/$flag" > "$d/result.out"
    cmp "$d/result.out" "$d/expected"
done
"$c" build "$fixture" $opts --explain-opt -o "$d/combined" > "$d/report"
grep -F 'outside fixed extent' "$d/report"
grep -F 'runtime check retained' "$d/report"
grep -E -- '--bounds-opt .*: [1-9]' "$d/report"
"$d/combined" > "$d/result.out"
cmp "$d/result.out" "$d/expected"
for fixture in memory collections result; do
    "$c" build "bootstrap/${fixture}_conformance.tk" $opts -o "$d/$fixture"
    (ulimit -v 16384; "$d/$fixture" owned)
done
"$c" run bootstrap/frontend_conformance.tk $opts
"$c" build bootstrap/tss_conformance.tk $opts -o "$d/tss"
"$d/tss"
cat > "$d/fail.c" <<'C'
#include <stddef.h>
void *realloc(void *p, size_t n) { (void)p; (void)n; return NULL; }
C
cc -c "$d/fail.c" -o "$d/fail.o"
cat > "$d/oom.tk" <<'TK'
fn main(): i32 {
    let mut a: i32[] = array_new()
    if array_push(a, 42) or array_capacity(a) != 0 or array_len(a) != 0 { return 1 }
    if array_set(a, 0, 1) { return 2 }
    return 0
}
TK
"$c" run "$d/oom.tk" $opts --link "$d/fail.o"
cat > "$d/E223.tk" <<'TK'
fn take(a: ref mut u8[], b: ref u8[]) {}
fn main() {
    let mut b: u8[] = array_new()
    take(b, b)
}
TK
printf 'fn main() {\n let x: u64 = 18446744073709551615\n print(x + 1)\n}\n' > "$d/E305.tk"
awk 'BEGIN {print "fn main() {"; for(i=0;i<520;i++) print "let x" i " = 0"
    for(i=0;i<260;i++) print "if true { print(0) }"; print "}"}' > "$d/E304.tk"
for code in E223 E304 E305; do
    if "$c" check "$d/$code.tk" > "$d/unchecked" 2>&1; then exit 1; fi
    grep -F "error[$code]" "$d/unchecked"
    if "$c" build "$d/$code.tk" $opts -o "$d/unexpected" > "$d/error" 2>&1; then exit 1; fi
    grep -F "error[$code]" "$d/error" || { cat "$d/error"; exit 1; }
done
cat > "$d/project.tkc" <<'TKC'
project: {name: "probe", entry: "main.tk"}
optimizations: {"bounds-opt": true, "copy-prop": true, lto: true, "whole-program": true, "explain-opt": true}
TKC
cp bootstrap/optimization_conformance.tk "$d/main.tk"
"$c" build "$d" -o "$d/project" > "$d/log"
for option in bounds-opt copy-prop lto whole-program; do grep -F -- "--$option (" "$d/log"; done
"$d/project" > "$d/result.out"
cmp "$d/result.out" "$d/expected"
bootstrap/verify_lto.sh "$c"

for fixture in ffi aggregate_abi; do
    stem="bootstrap/${fixture}_conformance"
    cc -c "$stem.c" -o "$d/helper.o"
    "$c" build "$stem.tk" $opts --link "$d/helper.o" -o "$d/$fixture"
    "$d/$fixture"
    if [ -n "${WIN_CC:-}" ]; then
        "$WIN_CC" -c "$stem.c" -o "$d/win-helper.o"
        TICK_LINKER="$WIN_CC" "$c" build "$stem.tk" $opts --target x86_64-pc-windows-gnu \
            --link "$d/win-helper.o" -o "$d/$fixture.exe"
        "${WINE:-wine}" "$d/$fixture.exe"
        objdump -h "$d/$fixture.exe" | grep -F .pdata
    fi
done
nm "$d/ffi" | grep -E ' T tick_callback$'
