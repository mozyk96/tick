#!/bin/sh
# Build the native Tick compiler from source without Rust.
#
# Chain: verified seed -> stage1 -> stage2, with seed == stage1 == stage2.
# Usage: sh bootstrap/bootstrap.sh [-o OUTPUT]   (default OUTPUT: build/tick)
set -eu

root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
seed_dir="$root/bootstrap/seed"
seed_name="tick-1.0.0-rc.1-x86_64-linux-gnu"
work="${TICK_BOOTSTRAP_DIR:-$root/build/bootstrap}"
output="$root/build/tick"

while [ $# -gt 0 ]; do
    case "$1" in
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
zstd -dq -c "$seed_dir/$seed_name.zst" > "$seed"
# Bind the digest to the executable we are about to run.
(cd "$work" && sha256sum "$seed_name") | cmp - "$seed_dir/SHA256SUMS" || {
    echo "bootstrap: seed SHA-256 mismatch" >&2
    exit 1
}
chmod 755 "$seed"

"$seed" build "$root/bootstrap/compiler.tk" --release -o "$work/stage1"
"$work/stage1" build "$root/bootstrap/compiler.tk" --release -o "$work/stage2"
if ! cmp -s "$work/stage1" "$work/stage2"; then
    echo "bootstrap: stage1 and stage2 differ" >&2
    exit 1
fi
if ! cmp -s "$seed" "$work/stage1"; then
    echo "bootstrap: stage1 differs from seed. Check compiler sources and linker (see bootstrap/README.md)." >&2
    exit 1
fi
echo "bootstrap: seed == stage1 == stage2"

mkdir -p "$(dirname "$output")"
cp "$work/stage2" "$output"
chmod 755 "$output"
echo "bootstrap: installed $output"
