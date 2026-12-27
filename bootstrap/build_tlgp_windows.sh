#!/bin/sh
# Experimental Win64 DirectX bridge. Run with a recent MinGW-w64 C++ toolchain
# (e.g. on Linux as a cross compiler, or in an MSYS2 MinGW64 shell).
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cxx=${CXX_WIN64:-x86_64-w64-mingw32-g++}
if [ -f "$root/setup.manifest" ]; then
    if [ ! -f "$root/native/tlgp/windows_dx.o" ]; then
        echo "Missing installed DirectX adapter; repair your Tick installation." >&2
        exit 1
    fi
else
    if ! command -v "$cxx" >/dev/null 2>&1; then
        echo "DirectX adapter requires modern MinGW-w64 C++ and DirectX headers: $cxx" >&2
        exit 1
    fi
    "$cxx" -std=c++17 -O2 -Wall -Wextra -fno-exceptions -fno-rtti -c "$root/native/tlgp/windows_dx.cpp" -o "$root/native/tlgp/windows_dx.o"
fi
if [ "$#" = 1 ] && [ "$1" = "--adapter" ]; then exit 0; fi
if [ "$#" -lt 2 ]; then echo "usage: $0 --adapter | PROJECT OUTPUT.exe" >&2; exit 2; fi
project=$1
output=$2
shift 2
export TICK_STDLIB="$root/stdlib"
"${TICK:-$root/bin/tick}" build "$project" --target x86_64-pc-windows-gnu --release -o "$output" "$@"
