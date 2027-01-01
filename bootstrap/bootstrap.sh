#!/bin/sh
# Build the native Tick compiler from source without Rust.
#
# Chain: verified seed -> stage1 -> stage2, with seed == stage1 == stage2.
# Usage: sh bootstrap/bootstrap.sh [--dev] [-o OUTPUT]   (default OUTPUT: build/tick)
set -eu

root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
seed_dir="$root/bootstrap/seed"
seed_name="tick-1.0.0-beta.2-x86_64-linux-gnu"
work="${TICK_BOOTSTRAP_DIR:-$root/build/bootstrap}"
output="$root/build/tick"
dev=0

while [ $# -gt 0 ]; do
    case "$1" in
        --dev) dev=1; shift ;;
        -o)
            [ $# -ge 2 ] || { echo "bootstrap: -o requires a path" >&2; exit 2; }
            output="$2"
            shift 2
            ;;
        *)
            echo "bootstrap: unknown argument: $1" >&2
            exit 2
            ;;
    esac
done

host=$(uname -s)
machine=$(uname -m)
if [ "$host" != "Linux" ] || [ "$machine" != "x86_64" ]; then
    echo "bootstrap: this seed runs on x86_64 Linux; host is $host $machine" >&2
    echo "bootstrap: produce a cross seed with the current compiler's own --target" >&2
    exit 2
fi

if ! command -v zstd >/dev/null 2>&1; then
    echo "bootstrap: zstd is required to unpack the seed" >&2
    exit 2
fi
if [ ! -f "$seed_dir/$seed_name.zst" ]; then
    echo "bootstrap: missing seed $seed_dir/$seed_name.zst" >&2
    exit 2
fi

mkdir -p "$work"
work=$(mktemp -d "$work/run.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM

seed="$work/$seed_name"
(cd "$work" && sh "$root/bootstrap/unpack_seed.sh" "$seed_name")

# Each generation must recompile the source, even in a cache-enabled shell.
unset TICK_CACHE_DIR
export TICK_STDLIB="$root/stdlib"
# Omit host-specific CRT debug paths from the fixed point.
export TICK_SEED_CC="${TICK_LINUX64_LINKER:-${TICK_LINKER:-cc}}"
export TICK_LINUX64_LINKER="$root/bootstrap/seed_linker.sh"
"$seed" build "$root/bootstrap/compiler.tk" --release -o "$work/stage1"
"$work/stage1" build "$root/bootstrap/compiler.tk" --release -o "$work/stage2"
if ! cmp -s "$work/stage1" "$work/stage2"; then
    echo "bootstrap: stage1 and stage2 differ" >&2
    exit 1
fi
if [ "$dev" = 0 ] && ! cmp -s "$seed" "$work/stage1"; then
    echo "bootstrap: stage1 differs from seed. Check compiler sources and linker (see bootstrap/README.md)." >&2
    exit 1
fi
if [ "$dev" = 1 ]; then
    echo "bootstrap: development build, stage1 == stage2"
else
    echo "bootstrap: seed == stage1 == stage2"
fi

mkdir -p "$(dirname "$output")"
cp "$work/stage2" "$output"
chmod 755 "$output"
echo "bootstrap: installed $output"
