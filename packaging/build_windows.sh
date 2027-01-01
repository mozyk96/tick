#!/bin/sh
# Cross-build the setup CLI and GUI using a modern Win64 MinGW toolchain.
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cd "$root"
cc=${CC_WIN64:-x86_64-w64-mingw32-gcc}
cxx=${CXX_WIN64:-x86_64-w64-mingw32-g++}
command -v "$cc" >/dev/null
command -v "$cxx" >/dev/null
export TICK_STDLIB="$root/stdlib" TICK_WIN64_LINKER="$cc"
TICK=$(realpath "${TICK:-$root/build/tick}")
[ -x "$TICK" ] || { echo "Build the verified Linux-hosted candidate first." >&2; exit 1; }
export TICK
mkdir -p build/windows
"$cc" -std=gnu11 -O2 -Wall -Wextra -c installer/platform.c -o build/windows/setup-platform.o
"$cc" -std=gnu11 -O2 -Wall -Wextra -c installer/font.c -o build/windows/setup-font.o
"$cxx" -std=c++17 -O2 -Wall -Wextra -fno-exceptions -fno-rtti -c native/tlgp/windows_dx.cpp -o build/windows/windows_dx.o
lib() {
    path=$("$cc" -print-file-name="$1")
    [ -f "$path" ] || { echo "Missing Win64 import library: $1" >&2; exit 1; }
    printf '%s\n' "$path"
}
rm -f build/windows/tick-setup.exe build/windows/tick-setup-gui.exe
"$TICK" build installer/main.tk --target x86_64-pc-windows-gnu --release -o build/windows/tick-setup.exe \
    --link "$root/build/windows/setup-platform.o" --link "$(lib libadvapi32.a)" --link "$(lib libuser32.a)" --link "$(lib libshell32.a)" --link "$(lib libole32.a)"
"$TICK" build installer/gui.tk --target x86_64-pc-windows-gnu --release -o build/windows/tick-setup-gui.exe \
    --link "$root/build/windows/setup-platform.o" --link "$root/build/windows/setup-font.o" --link "$root/build/windows/windows_dx.o" \
    --link "$(lib libd3d11.a)" --link "$(lib libd3d12.a)" --link "$(lib libdxgi.a)" --link "$(lib libd3dcompiler.a)" \
    --link "$(lib libgdi32.a)" --link "$(lib libstdc++.a)" --link "$(lib libadvapi32.a)" --link "$(lib libuser32.a)" \
    --link "$(lib libshell32.a)" --link "$(lib libole32.a)" --link "$(lib libuuid.a)"

# Prebuilt tools must be present in the Windows payload together with its
# matching native adapter. These are not the Linux binaries.
rm -f build/windows/glide-native.exe build/windows/glide-check.exe
"$TICK" build examples/glide_check.tk --target x86_64-pc-windows-gnu --release -o build/windows/glide-check.exe
"$TICK" build examples/glide_wayland.tk --target x86_64-pc-windows-gnu --release -o build/windows/glide-native.exe \
    --link "$root/build/windows/windows_dx.o" \
    --link "$(lib libd3d11.a)" --link "$(lib libd3d12.a)" --link "$(lib libdxgi.a)" --link "$(lib libd3dcompiler.a)" \
    --link "$(lib libgdi32.a)" --link "$(lib libstdc++.a)" --link "$(lib libuser32.a)" --link "$(lib libole32.a)" --link "$(lib libuuid.a)"
