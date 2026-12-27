#!/bin/sh
# Build the optional Linux platform adapter and link a Tick program against it.
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
if [ "$#" -lt 2 ]; then echo "usage: $0 SOURCE.tk OUTPUT [tick build options]" >&2; exit 2; fi
source=$1
output=$2
shift 2
if [ -f "$root/setup.manifest" ]; then
    adapter_dir=$(mktemp -d)
    trap 'rm -rf -- "$adapter_dir"' EXIT
else
    adapter_dir="$root/build/tlgp"
    mkdir -p "$adapter_dir"
fi
cc=${CC:-cc}
"$cc" -std=gnu11 -O2 -Wall -Wextra -Werror -c "$root/native/tlgp/wayland_gpu.c" -o "$adapter_dir/wayland_gpu.o"
lib() {
    path=$(ldconfig -p | awk -v n="$1" '$1==n && /x86-64/ && !found { print $NF; found=1 }')
    if [ ! -f "$path" ]; then echo "missing system library $1" >&2; exit 1; fi
    printf '%s\n' "$path"
}
export TICK_STDLIB="$root/stdlib"
"${TICK:-$root/bin/tick}" build "$source" --release -o "$output" \
  --link "$adapter_dir/wayland_gpu.o" \
  --link "$(lib libwayland-client.so.0)" --link "$(lib libwayland-egl.so.1)" \
  --link "$(lib libvulkan.so.1)" --link "$(lib libEGL.so.1)" --link "$(lib libGLESv2.so.2)" --link "$(lib libm.so.6)" \
  --link "$(lib libpangocairo-1.0.so.0)" --link "$(lib libpango-1.0.so.0)" \
  --link "$(lib libcairo.so.2)" --link "$(lib libgobject-2.0.so.0)" "$@"
