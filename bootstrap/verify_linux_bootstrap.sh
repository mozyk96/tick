#!/bin/sh
# Rebuild the complete Linux x86-64 object compiler without invoking Stage 0
# after the first build. The host C driver links Tick objects against the CRT.
set -eu
cd "$(dirname "$0")/.."
stage0=${1:-target/debug/tick}
linker=${CC:-cc}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT HUP INT TERM

"$stage0" build bootstrap/compiler.tk --release -o "$work/stage1"
env -i PATH= "$work/stage1" emit-object bootstrap/compiler.tk "$work/stage2.o"
"$linker" "$work/stage2.o" -o "$work/stage2"
env -i PATH= "$work/stage2" emit-object bootstrap/compiler.tk "$work/stage3.o"
cmp "$work/stage2.o" "$work/stage3.o"
"$linker" "$work/stage3.o" -o "$work/stage3"

for stage in stage2 stage3; do
    env -i PATH= "$work/$stage" emit-object examples/hello.tk "$work/$stage-hello.o"
    "$linker" "$work/$stage-hello.o" -o "$work/$stage-hello"
    "$work/$stage-hello" > "$work/$stage-hello.out"
    printf 'Hello, Tick!\n42\n' | cmp - "$work/$stage-hello.out"
done
cmp "$work/stage2-hello.o" "$work/stage3-hello.o"

env -i PATH= "$work/stage2" emit-object bootstrap/frontend_conformance.tk "$work/frontend.o"
"$linker" "$work/frontend.o" -o "$work/frontend"
"$work/frontend"

sha256sum "$work/stage2.o" "$work/stage3.o"
