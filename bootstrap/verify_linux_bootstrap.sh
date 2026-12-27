#!/bin/sh
# Rebuild the complete Linux x86-64 object compiler without invoking Stage 0
# after the first build. The host C driver links Tick objects against the CRT.
set -eu
cd "$(dirname "$0")/.."
repo=$PWD
stage0=${1:-build/tick}
linker=${CC:-cc}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT HUP INT TERM

"$stage0" build bootstrap/compiler.tk --release -o "$work/stage1"
env -i PATH= "$work/stage1" emit-object bootstrap/compiler.tk "$work/stage2.o"
"$linker" "$work/stage2.o" -o "$work/stage2"
env -i PATH= "$work/stage2" emit-object bootstrap/compiler.tk "$work/stage3.o"
cmp "$work/stage2.o" "$work/stage3.o"
"$linker" "$work/stage3.o" -o "$work/stage3"

for stage in stage2 stage3; do
    env -i PATH= "$work/$stage" emit-object examples/hello.tk "$work/$stage-hello.o"
    "$linker" "$work/$stage-hello.o" -o "$work/$stage-hello"
    "$work/$stage-hello" > "$work/$stage-hello.out"
    printf 'Hello, Tick!\n42\n' | cmp - "$work/$stage-hello.out"
done
cmp "$work/stage2-hello.o" "$work/stage3-hello.o"

env -i PATH= "$work/stage2" emit-object bootstrap/frontend_conformance.tk "$work/frontend.o"
"$linker" "$work/frontend.o" -o "$work/frontend"
"$work/frontend"

env -i PATH= "$work/stage2" emit-object bootstrap/tkc_conformance.tk "$work/tkc.o"
"$linker" "$work/tkc.o" -o "$work/tkc"
"$work/tkc"

env -i PATH= "$work/stage2" emit-object bootstrap/module_alias_conformance.tk "$work/alias.o"
"$linker" "$work/alias.o" -o "$work/alias"
"$work/alias" > "$work/alias.out"
printf '42\n' | cmp - "$work/alias.out"
env -i PATH= "$work/stage2" emit-object bootstrap/arguments_conformance.tk "$work/arguments.o"
"$linker" "$work/arguments.o" -o "$work/arguments"
"$work/arguments"
"$work/stage2" run bootstrap/target_conformance.tk
"$work/stage2" run bootstrap/result_conformance.tk --release -- 'owned Ж'
"$work/stage2" run bootstrap/collections_conformance.tk --release -- owned
"$work/stage2" run bootstrap/conversions_conformance.tk --release

"$linker" -c bootstrap/ffi_conformance.c -o "$work/ffi-helper.o"
ar rcs "$work/ffi helper.a" "$work/ffi-helper.o"
"$work/stage2" run bootstrap/ffi_conformance.tk --release --link "$work/ffi helper.a"
"$linker" -c bootstrap/aggregate_abi_conformance.c -o "$work/aggregate-helper.o"
"$work/stage2" run bootstrap/aggregate_abi_conformance.tk --release --link "$work/aggregate-helper.o"

env -i PATH= "$work/stage2" emit-object bootstrap/text_escape_conformance.tk "$work/text-escape.o"
"$linker" "$work/text-escape.o" -o "$work/text-escape"
"$work/text-escape" 'Ж 😀 "quote"' '' > "$work/text-escape.out"
printf 'hé\t世界\n@literal\n{Tick}\t@line@\ntail@\nЖ 😀 "quote"\n\n' | cmp - "$work/text-escape.out"

env -i PATH= TICK_STDLIB=stdlib "$work/stage2" emit-object bootstrap/math_conformance.tk "$work/math.o"
"$linker" "$work/math.o" -lm -o "$work/math"
"$work/math"
env -i PATH= TICK_STDLIB=stdlib "$work/stage2" emit-object bootstrap/stdlib_text_conformance.tk "$work/stdlib-text.o"
"$linker" "$work/stdlib-text.o" -o "$work/stdlib-text"
"$work/stdlib-text"
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_bytes_conformance.tk
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_collections_conformance.tk --release
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_compute_conformance.tk --release
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_json_conformance.tk --release
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_toml_conformance.tk --release
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_testing_conformance.tk --release
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_crypto_conformance.tk --release
TICK_STDLIB=stdlib timeout 15 "$work/stage2" run bootstrap/stdlib_services_conformance.tk --release
env -i PATH= TICK_STDLIB=stdlib "$work/stage2" emit-object bootstrap/stdlib_sys_conformance.tk "$work/stdlib-sys.o"
"$linker" "$work/stdlib-sys.o" -o "$work/stdlib-sys"
"$work/stdlib-sys" "$work/$(printf '\320\226').txt" "$work/math"
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_file_conformance.tk --release -- "$work/$(printf '\320\227').txt"
TICK_STDLIB=stdlib "$work/stage2" build bootstrap/stdlib_io_conformance.tk -o "$work/stdlib-io"
printf 'hé\r\nexcess\nfin' | "$work/stdlib-io" > "$work/stdio.out" 2> "$work/stdio.err"
printf 'A\000B\n\377' | cmp - "$work/stdio.out"
printf 'err\n\377' | cmp - "$work/stdio.err"
printf 'a\377a\000b' | "$work/stdlib-io" binary
for fixture in network sync hw process; do
    TICK_STDLIB=stdlib "$work/stage2" build "bootstrap/stdlib_${fixture}_conformance.tk" --release -o "$work/$fixture"
    timeout 20 "$work/$fixture" "$work/$fixture"
done
TICK_STDLIB=stdlib "$work/stage2" run bootstrap/stdlib_host_conformance.tk
# Remove unused pthread entry points before testing standalone syscall emission.
TICK_STDLIB=stdlib "$work/stage2" build bootstrap/stdlib_host_conformance.tk --prune-functions -o "$work/stdlib-host"
"$work/stdlib-host"
if readelf -l "$work/stdlib-host" | grep -q INTERP; then
    exit 1
fi


"$work/stage2" build bootstrap/linux_syscall_conformance.tk -o "$work/kernel-io"
LC_ALL=C readelf -W -l "$work/kernel-io" > "$work/kernel-io.headers"
LC_ALL=C readelf -W -d "$work/kernel-io" > "$work/kernel-io.dynamic"
LC_ALL=C readelf -W -r "$work/kernel-io" > "$work/kernel-io.relocations"
if grep -F 'INTERP' "$work/kernel-io.headers" || grep -F '(NEEDED)' "$work/kernel-io.dynamic"; then exit 1; fi
grep -Eq 'FLAGS_1.*[[:space:]]PIE([[:space:]]|$)' "$work/kernel-io.dynamic"
grep -F 'There are no relocations' "$work/kernel-io.relocations" > /dev/null
(
    cd "$work"
    printf 'A\000B\377' > kernel.in
    ./kernel-io first second < kernel.in > kernel.out
    cmp kernel.in kernel.out
    cmp kernel.in io.bin
)

# Exercise the standard driver after independent object reproduction.
"$work/stage2" build bootstrap/compiler.tk --release -o "$work/stage3-release"
"$work/stage3" build bootstrap/compiler.tk --release -o "$work/stage4-release"
cmp "$work/stage3-release" "$work/stage4-release"

(
    cd "$work"
    "$work/stage2" new example
    cd example
    "$work/stage2" fmt --check
    "$work/stage2" check
    "$work/stage2" run --release > "$work/project.out"
    printf 'Hello, Tick!\n' | cmp - "$work/project.out"
    "$work/stage2" build
    "$work/stage2" clean
    test ! -e build/tick-build-0/program
    printf 'fn main(): i32 { return 0 }\n' > tests/pass.tk
    "$work/stage2" test
    "$work/stage2" test --filter pass | grep -F '1 passed, 0 failed, 0 filtered'
    "$work/stage2" test --filter missing | grep -F '0 passed, 0 failed, 1 filtered'
    "$work/stage2" emit-library-object "$repo/bootstrap/package_export.tk" "$work/library-linux.o"
    "$work/stage2" emit-library-object "$repo/bootstrap/package_export.tk" "$work/library-win.o" --target x86_64-pc-windows-gnu
    "$work/stage2" pack arithmetic 1.2.3 "$repo/bootstrap/package_interface.tk" "$work/library.tkl" \
        x86_64-unknown-linux-gnu "$work/library-linux.o" x86_64-pc-windows-gnu "$work/library-win.o"
    cp "$repo/bootstrap/package_conformance.tk" src/main.tk
    "$work/stage2" add "$work/library.tkl"
    "$work/stage2" run --release
    printf '\n' >> tick.lock
    if "$work/stage2" check; then exit 1; fi
    "$work/stage2" add "$work/library.tkl"
    "$work/stage2" check
    "$work/stage2" check src/main.tk
)

if [ -n "${TICK_RELEASE_OUT:-}" ]; then
    cp "$work/stage3.o" "$TICK_RELEASE_OUT/tick-linux.o"
    cp "$work/stage3" "$TICK_RELEASE_OUT/tick-linux"
fi
sha256sum "$work/stage2.o" "$work/stage3.o"
