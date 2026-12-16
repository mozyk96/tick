#!/bin/sh
# Compare the host cross-build and two target-hosted builds with a pinned seed.
set -eu
cd "$(dirname "$0")/.."
case "${1:-}" in
    win64)
        target=x86_64-pc-windows-gnu
        suffix=.exe
        linker=${WIN_CC:-x86_64-w64-mingw32-gcc}
        runner=${WINE:-wine}
        ;;
    aarch64)
        target=aarch64-linux-gnu
        suffix=
        linker=${ARM64_CC:-aarch64-linux-gnu-gcc}
        runner=${ARM64_RUNNER:-qemu-aarch64}
        ;;
    *) echo "usage: $0 win64|aarch64 [host-compiler]" >&2; exit 2 ;;
esac
host=${2:-build/tick}
mkdir -p build
work=$(mktemp -d build/cross-seed.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
name=tick-1.0.0-rc.1-$target$suffix
root=$PWD
(cd "$work" && sh "$root/bootstrap/unpack_seed.sh" "$name")

# Pin the PE timestamp. Use the same external driver for all three links.
export SOURCE_DATE_EPOCH=1
"$host" emit-object bootstrap/compiler.tk "$work/host.o" --target "$target"
"$linker" "$work/host.o" -o "$work/host$suffix"
cmp "$work/$name" "$work/host$suffix"
compiler="$work/$name"
for stage in stage1 stage2; do
    "$runner" "$compiler" emit-object bootstrap/compiler.tk "$work/$stage.o" --target "$target"
    cmp "$work/host.o" "$work/$stage.o"
    compiler="$work/$stage$suffix"
    "$linker" "$work/$stage.o" -o "$compiler"
    cmp "$work/$name" "$compiler"
done
echo "$target: host cross-build == seed == stage1 == stage2"
