#!/bin/sh
# Cross-link a Win64 compiler, then rebuild it twice using Win64 Tick.
# WINE can name a runner wrapper. CC must be a Win64 GNU linker driver.
# Set WIN_TICK_LINKER to a Windows driver path to exercise host linking too.
set -eu
cd "$(dirname "$0")/.."
stage0=${1:-target/debug/tick}
linker=${CC:-x86_64-w64-mingw32-gcc}
runner=$(command -v "${WINE:-wine}")
mkdir -p build
work=$(mktemp -d build/verify-win64.XXXXXX)
trap 'rm -rf -- "$work"' EXIT HUP INT TERM

"$stage0" build bootstrap/compiler.tk --release -o "$work/linux-stage1"
"$work/linux-stage1" emit-object bootstrap/compiler.tk "$work/win-stage1.o" --target x86_64-pc-windows-gnu
"$linker" "$work/win-stage1.o" -o "$work/win-stage1.exe"
"$runner" "$work/win-stage1.exe" emit-object bootstrap/compiler.tk "$work/win-stage2.o"
cmp "$work/win-stage1.o" "$work/win-stage2.o"
"$linker" "$work/win-stage2.o" -o "$work/win-stage2.exe"
PATH= "$runner" "$work/win-stage2.exe" emit-object bootstrap/compiler.tk "$work/win-stage3.o"
cmp "$work/win-stage2.o" "$work/win-stage3.o"
if [ -n "${WIN_TICK_LINKER:-}" ]; then
    TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$work/win-stage2.exe" build bootstrap/compiler.tk --release -o "$work/win-linked.exe"
    "$runner" "$work/win-linked.exe" emit-object bootstrap/compiler.tk "$work/win-linked.o"
    cmp "$work/win-stage3.o" "$work/win-linked.o"
fi

"$runner" "$work/win-stage2.exe" emit-object bootstrap/windows_file_conformance.tk "$work/file.o"
"$linker" "$work/file.o" -o "$work/file.exe"
"$runner" "$work/win-stage2.exe" emit-object bootstrap/module_alias_conformance.tk "$work/alias.o"
"$linker" "$work/alias.o" -o "$work/alias.exe"
"$runner" "$work/alias.exe" > "$work/alias.out"
printf '42\n' | cmp - "$work/alias.out"
"$runner" "$work/win-stage2.exe" emit-object bootstrap/arguments_conformance.tk "$work/arguments.o"
"$linker" "$work/arguments.o" -o "$work/arguments.exe"
"$runner" "$work/arguments.exe"
"$runner" "$work/win-stage2.exe" emit-object bootstrap/target_conformance.tk "$work/target.o"
"$linker" "$work/target.o" -o "$work/target.exe"
"$runner" "$work/target.exe"
"$runner" "$work/win-stage2.exe" emit-object bootstrap/result_conformance.tk "$work/result.o"
"$linker" "$work/result.o" -o "$work/result.exe"
"$runner" "$work/result.exe" 'owned Ж'
"$runner" "$work/win-stage2.exe" emit-object bootstrap/collections_conformance.tk "$work/collections.o"
"$linker" "$work/collections.o" -o "$work/collections.exe"
"$runner" "$work/collections.exe" owned
"$runner" "$work/win-stage2.exe" emit-object bootstrap/conversions_conformance.tk "$work/conversions.o"
"$linker" "$work/conversions.o" -o "$work/conversions.exe"
"$runner" "$work/conversions.exe"
"$runner" "$work/win-stage2.exe" emit-library-object bootstrap/package_export.tk "$work/library-win.o"
"$runner" "$work/win-stage2.exe" emit-library-object bootstrap/package_export.tk "$work/library-linux.o" --target x86_64-unknown-linux-gnu
"$runner" "$work/win-stage2.exe" pack arithmetic 1.2.3 bootstrap/package_interface.tk "$work/library.tkl" \
    x86_64-unknown-linux-gnu "$work/library-linux.o" x86_64-pc-windows-gnu "$work/library-win.o"
(
    compiler="$PWD/$work/win-stage2.exe"
    cp bootstrap/package_conformance.tk "$work/library-main.tk"
    cd "$work"
    "$runner" "$compiler" new library_consumer
    cd library_consumer
    cp ../library-main.tk src/main.tk
    "$runner" "$compiler" add ../library.tkl
    "$runner" "$compiler" check
    "$runner" "$compiler" check src/main.tk
    if [ -n "${WIN_TICK_LINKER:-}" ]; then
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" run --release
    fi
)
"$linker" -fno-sanitize=all -c bootstrap/ffi_conformance.c -o "$work/ffi-helper.o"
"$runner" "$work/win-stage2.exe" emit-object bootstrap/ffi_conformance.tk "$work/ffi.o"
"$linker" "$work/ffi.o" "$work/ffi-helper.o" -o "$work/ffi.exe"
"$runner" "$work/ffi.exe"
"$linker" -fno-sanitize=all -c bootstrap/aggregate_abi_conformance.c -o "$work/aggregate-helper.o"
"$runner" "$work/win-stage2.exe" emit-object bootstrap/aggregate_abi_conformance.tk "$work/aggregate.o"
"$linker" "$work/aggregate.o" "$work/aggregate-helper.o" -o "$work/aggregate.exe"
"$runner" "$work/aggregate.exe"
if [ -n "${WIN_TICK_LINKER:-}" ]; then
    TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$work/win-stage2.exe" run bootstrap/ffi_conformance.tk --release --link="$work/ffi-helper.o"
fi

"$runner" "$work/win-stage2.exe" emit-object bootstrap/text_escape_conformance.tk "$work/text-escape.o"
"$linker" "$work/text-escape.o" -o "$work/text-escape.exe"
"$runner" "$work/text-escape.exe" 'Ж 😀 "quote"' '' > "$work/text-escape.out"
printf 'hé\t世界\n@literal\n{Tick}\t@line@\ntail@\nЖ 😀 "quote"\n\n' | cmp - "$work/text-escape.out"
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/math_conformance.tk "$work/math.o"
"$linker" "$work/math.o" -o "$work/math.exe"
"$runner" "$work/math.exe"
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/stdlib_text_conformance.tk "$work/stdlib-text.o"
"$linker" "$work/stdlib-text.o" -o "$work/stdlib-text.exe"
"$runner" "$work/stdlib-text.exe"
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/stdlib_bytes_conformance.tk "$work/stdlib-bytes.o"
"$linker" "$work/stdlib-bytes.o" -o "$work/stdlib-bytes.exe"
"$runner" "$work/stdlib-bytes.exe"
for fixture in collections compute json testing toml; do
    TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object "bootstrap/stdlib_${fixture}_conformance.tk" "$work/stdlib-$fixture.o"
    "$linker" "$work/stdlib-$fixture.o" -lbcrypt -o "$work/stdlib-$fixture.exe"
    "$runner" "$work/stdlib-$fixture.exe"
done
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/stdlib_crypto_conformance.tk "$work/stdlib-crypto.o"
"$linker" "$work/stdlib-crypto.o" -lbcrypt -o "$work/stdlib-crypto.exe"
"$runner" "$work/stdlib-crypto.exe"
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/stdlib_services_conformance.tk "$work/stdlib-services.o"
"$linker" "$work/stdlib-services.o" -lbcrypt -lws2_32 -o "$work/stdlib-services.exe"
timeout 15 "$runner" "$work/stdlib-services.exe"
if [ -n "${WIN_TICK_LINKER:-}" ]; then
    TICK_STDLIB=stdlib TICK_LINKER="$WIN_TICK_LINKER" timeout 15 "$runner" "$work/win-stage2.exe" run bootstrap/stdlib_services_conformance.tk --release
fi
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/stdlib_sys_conformance.tk "$work/stdlib-sys.o"
"$linker" "$work/stdlib-sys.o" -o "$work/stdlib-sys.exe"
"$runner" "$work/stdlib-sys.exe" "$work/$(printf '\320\226').txt" "$work/math.exe"
for fixture in file io; do
    TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object "bootstrap/stdlib_${fixture}_conformance.tk" "$work/stdlib-$fixture.o"
    "$linker" "$work/stdlib-$fixture.o" -o "$work/stdlib-$fixture.exe"
done
"$runner" "$work/stdlib-file.exe" "$work/$(printf '\320\227').txt"
printf 'hé\r\nexcess\nfin' | "$runner" "$work/stdlib-io.exe" > "$work/stdio.out" 2> "$work/stdio.err"
printf 'A\000B\n\377' | cmp - "$work/stdio.out"
printf 'err\n\377' | cmp - "$work/stdio.err"
printf 'a\377a\000b' | "$runner" "$work/stdlib-io.exe" binary
for fixture in network sync hw process; do
    TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object "bootstrap/stdlib_${fixture}_conformance.tk" "$work/$fixture.o"
    "$linker" "$work/$fixture.o" -lws2_32 -lbcrypt -luser32 -o "$work/$fixture.exe"
    timeout 20 "$runner" "$work/$fixture.exe" "$work/$fixture.exe"
done
TICK_STDLIB=stdlib "$runner" "$work/win-stage2.exe" emit-object bootstrap/stdlib_host_conformance.tk "$work/stdlib-host.o"
"$linker" "$work/stdlib-host.o" -lbcrypt -o "$work/stdlib-host.exe"
"$runner" "$work/stdlib-host.exe"

mkdir "$work/file-run"
(
    cd "$work/file-run"
    "$runner" ../file.exe
    filename=$(printf '\320\226')
    printf '\320\226' | cmp - "$filename"
    test "$(ls -A | wc -l)" -eq 1
)
(
    compiler="$PWD/$work/win-stage2.exe"
    text_fixture="$PWD/bootstrap/text_escape_conformance.tk"
    text_output="$PWD/$work/text-escape.out"
    cd "$work"
    "$runner" "$compiler" new project
    cd project/src
    "$runner" "$compiler" fmt --check
    "$runner" "$compiler" check
    "$runner" "$compiler" check '.\main.tk'
    cd ..
    if [ -n "${WIN_TICK_LINKER:-}" ]; then
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" build -o example.exe
        "$runner" ./example.exe > example.out
        printf 'Hello, Tick!\n' | cmp - example.out
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" run > run.out
        cmp example.out run.out
        test ! -e .tick-link-0
        non_ascii="src/$(printf '\320\226').tk"
        cp -- "$text_fixture" "$non_ascii"
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" run "$non_ascii" -- 'Ж 😀 "quote"' '' > unicode.out
        cmp "$text_output" unicode.out
        printf 'fn main(): i32 = 0\n' >"tests/$(printf '\320\226').tk"
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" test > test.out
        grep -F '1 passed, 0 failed' test.out
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" build
        test -f build/tick-build-0/.tick-build
        : > build/tick-build-0/untracked.txt
        "$runner" "$compiler" clean
        test -f build/tick-build-0/program.exe
        test -f build/tick-build-0/untracked.txt
        rm -- build/tick-build-0/untracked.txt
        "$runner" "$compiler" clean
        test ! -e build/tick-build-0
        TICK_LINKER="$WIN_TICK_LINKER" "$runner" "$compiler" build
        printf 'changed\n' >> build/tick-build-0/program.exe
        "$runner" "$compiler" clean
        test -f build/tick-build-0/program.exe
        test -f build/tick-build-0/.tick-build
    fi
)
# Check Windows-to-Linux emission independently of the target linker.
"$runner" "$work/win-stage2.exe" emit-object examples/hello.tk "$work/reverse.o" --target x86_64-unknown-linux-gnu
"$work/linux-stage1" emit-object examples/hello.tk "$work/native.o"
cmp "$work/native.o" "$work/reverse.o"
if [ -n "${WIN_LINUX_LINKER:-}" ]; then
    TICK_LINUX64_LINKER="$WIN_LINUX_LINKER" "$runner" "$work/win-stage2.exe" build examples/hello.tk --target x86_64-unknown-linux-gnu -o "$work/reverse"
    chmod +x "$work/reverse"
    "$work/reverse" > "$work/reverse.out"
    printf 'Hello, Tick!\n42\n' | cmp - "$work/reverse.out"
fi
if [ -n "${TICK_RELEASE_OUT:-}" ]; then
    cp "$work/win-stage3.o" "$TICK_RELEASE_OUT/tick-win64.o"
    cp "$work/win-stage2.exe" "$TICK_RELEASE_OUT/tick.exe"
fi
sha256sum "$work"/win-stage[123].o
