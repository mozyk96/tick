#!/bin/sh
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cd "$root"
mkdir -p build
cc -std=gnu11 -O2 -Wall -Wextra -Werror -c installer/platform.c -o build/setup-platform.o
rm -f build/tick-setup
TICK_STDLIB="$root/stdlib" "${TICK:-$root/bin/tick}" build installer/main.tk --release --link "$root/build/setup-platform.o" -o build/tick-setup
python3 installer/tests/test_setup.py
