#!/bin/sh
# Cross-link a Win64 compiler, then rebuild it twice using Win64 Tick.
# WINE can name a runner wrapper. CC must be a Win64 GNU linker driver.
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

"$runner" "$work/win-stage2.exe" emit-object bootstrap/windows_file_conformance.tk "$work/file.o"
"$linker" "$work/file.o" -o "$work/file.exe"
mkdir "$work/file-run"
(
    cd "$work/file-run"
    "$runner" ../file.exe
    filename=$(printf '\320\226')
    printf '\320\226' | cmp - "$filename"
    test "$(ls -A | wc -l)" -eq 1
)
sha256sum "$work"/win-stage[123].o
