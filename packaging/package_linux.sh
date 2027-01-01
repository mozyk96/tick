#!/bin/sh
# Assemble a Linux x86-64 release from the verified SDK and native Setup.
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
cd "$root"
out=$(realpath -m "${1:-build/release-linux}")
mkdir -p "$out"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT HUP INT TERM
stage="$work/Tick-Setup"
mkdir "$stage"
# The package must use the same native compiler to build and install the SDK.
# Default to a strict fixed-point bootstrap; an explicit TICK selects a
# separately verified development candidate for local packaging tests.
if [ -z "${TICK:-}" ]; then
    sh bootstrap/bootstrap.sh -o build/tick
    TICK="$root/build/tick"
else
    TICK=$(realpath "$TICK")
fi
export TICK
sh packaging/build_cli.sh
sh packaging/build_gui.sh
python3 packaging/make_payload.py --output "$stage/payload" --compiler "$TICK"
install -m755 build/tick-setup build/tick-setup-gui packaging/install.sh packaging/setup-gui.sh "$stage"
install -m644 installer/ui/setup.gld INSTALL.md "$stage"
mkdir "$stage/fonts"
install -m644 installer/ui/fonts/* "$stage/fonts"
LIBGL_ALWAYS_SOFTWARE=1 build/tick-setup-gui "$stage/payload" "$stage/setup.gld" /home/user/.local/share/tick --preview "$work/setup.ppm"
LIBGL_ALWAYS_SOFTWARE=1 build/tick-setup-gui "$stage/payload" "$stage/setup.gld" /home/user/.local/share/tick --preview "$work/complete.ppm" complete
python3 - "$work" "$out" <<'PY'
import sys
from pathlib import Path
from PIL import Image
work, out = map(Path, sys.argv[1:])
Image.open(work/"setup.ppm").save(out/"Tick-Setup.png")
Image.open(work/"complete.ppm").save(out/"Tick-Setup-complete.png")
PY
tar --sort=name --mtime="@${SOURCE_DATE_EPOCH:-0}" --owner=0 --group=0 --numeric-owner -cf - -C "$work" Tick-Setup | gzip -n > "$out/Tick-Setup-Linux-x86_64.tar.gz"
(cd "$out" && sha256sum Tick-Setup-Linux-x86_64.tar.gz > SHA256SUMS)
