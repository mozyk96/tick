#!/bin/bash
# Local SDK regression gate; no publication, packaging or release artifacts.
set -euo pipefail
cd "$(dirname "$0")/.."
export TICK="$(realpath "${1:-bin/tick}")" TICK_STDLIB="$PWD/stdlib"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
for name in math_vectors formulas math_formula phys phys_world phys_rigid2 phys_rigid3 glide_motion glide_reveal glide_animation glide_grid glide_focus glide_input glide_textfield glide_scroll tlgp_scene zip; do
    "$TICK" build "bootstrap/stdlib_${name}_conformance.tk" --release -o "$work/$name"
    "$work/$name"
done
# Existing standard-library behavior is part of the 1.x contract too.
for name in binary_wide bytes collections compute crypto device file_binary host hw json network scoped_network services sync system_bits testing text toml tlgp tlgp_core glide; do
    "$TICK" build "bootstrap/stdlib_${name}_conformance.tk" --release -o "$work/$name"
    (cd "$work" && timeout 30 "./$name")
done
# Exercise both opaque file bindings and explicit slots passed into helpers.
"$TICK" build bootstrap/stdlib_file_conformance.tk --release -o "$work/file-lifetime"
"$work/file-lifetime" "$work/file-lifetime.txt"
# Stream ownership includes the documented worker move, not arbitrary slot loans.
"$TICK" build bootstrap/workers_conformance.tk --release -o "$work/workers"
timeout 30 "$work/workers"
cc -c native/system/x86_64_mapping.S -o "$work/mapping.o"
cc -c native/system/x86_64_raw.S -o "$work/raw.o"
"$TICK" build bootstrap/stdlib_mapping_conformance.tk --release --link "$work/mapping.o" --link "$work/raw.o" -o "$work/mapping"
"$work/mapping"
cc -c native/system/x86_64_cpu.S -o "$work/cpu.o"
cc -std=c11 -Wall -Wextra -Werror -c bootstrap/cpu_native_conformance.c -o "$work/cpu-fixture.o"
"$TICK" build bootstrap/stdlib_cpu_native_conformance.tk --release --link "$work/cpu.o" --link "$work/cpu-fixture.o" -o "$work/cpu"
"$work/cpu"
"$work/zip" "$work/fixture.zip"
python3 - "$work/fixture.zip" <<'PYZIP'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as z:
    assert z.testzip() is None
    assert z.read("folder/test.txt") == b"123456789"
PYZIP
python3 bootstrap/verify_compression.py
bash bootstrap/verify_registry.sh "$TICK"
sh bootstrap/build_tlgp_wayland.sh bootstrap/stdlib_tlgp_liquid_conformance.tk "$work/liquid"
LIBGL_ALWAYS_SOFTWARE=1 "$work/liquid" opengl
python3 bootstrap/verify_tlgp_wayland.py
python3 bootstrap/verify_glide_app.py
python3 bootstrap/verify_glide_multi.py
sh packaging/build_cli.sh
sh packaging/build_gui.sh
python3 installer/tests/test_gui.py
python3 installer/tests/test_payload.py
python3 bootstrap/verify_tlgp_vulkan.py
# Check Win64 code generation even on a Linux-only host. This is not linking
# the native Windows adapters or running Windows executables.
"$TICK" emit-object installer/main.tk "$work/setup-cli.obj" --target x86_64-pc-windows-gnu
"$TICK" emit-object installer/gui.tk "$work/setup-gui.obj" --target x86_64-pc-windows-gnu
"$TICK" emit-object examples/glide_wayland.tk "$work/glide.obj" --target x86_64-pc-windows-gnu
for name in math_formula phys_rigid3 zip glide_animation glide_input; do
    "$TICK" emit-object "bootstrap/stdlib_${name}_conformance.tk" "$work/$name.obj" --target x86_64-pc-windows-gnu
done
python3 - "$work" <<'PYCOFF'
import pathlib, sys
for name in ("setup-cli", "setup-gui", "glide", "math_formula", "phys_rigid3", "zip", "glide_animation", "glide_input"):
    assert (pathlib.Path(sys.argv[1]) / (name + ".obj")).read_bytes()[:2] == b"\x64\x86"
PYCOFF
python3 docs/render.py --reference-only --check
python3 -B docs/check_compatibility.py
echo "Local SDK regression gate passed (see explicit hardware skips above)."
