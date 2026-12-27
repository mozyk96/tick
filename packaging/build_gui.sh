#!/bin/sh
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cd "$root"
mkdir -p build
cc -std=gnu11 -O2 -Wall -Wextra -Werror -c installer/platform.c -o build/setup-platform.o
cc -std=gnu11 -O2 -Wall -Wextra -Werror -c installer/font.c -o build/setup-font.o
rm -f build/tick-setup-gui
sh bootstrap/build_tlgp_wayland.sh installer/gui.tk build/tick-setup-gui --link "$root/build/setup-platform.o" --link "$root/build/setup-font.o"
