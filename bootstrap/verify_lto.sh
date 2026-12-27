#!/bin/sh
# Focused mixed-version archive, ABI and inlining probes. Run from repo root.
set -eu
compiler=$(realpath "$1")
repo=$PWD
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cd "$d"
printf 'public extern "C" fn answer(): i32\npublic extern "C" fn mask(x: i32): i32\npublic extern "C" fn unused(): i32\n' > api.tk
cat > unit.tk <<'UNIT'
fn private_value(): i32 { return 42 }
export "C" fn answer(): i32 { return private_value() }
export "C" fn mask(x: i32): i32 { return x & 15 }
export "C" fn unused(): i32 { return 19 }
UNIT
"$compiler" pack portable 1.0.0 api.tk portable.tkl --lto unit.tk
if "$compiler" pack wrong 1.0.0 "$repo/bootstrap/package_interface.tk" wrong.tkl --lto unit.tk; then exit 1; fi
"$compiler" emit-library-object "$repo/bootstrap/package_export.tk" legacy.o
"$compiler" pack arithmetic 1.2.3 "$repo/bootstrap/package_interface.tk" legacy.tkl x86_64-unknown-linux-gnu legacy.o
"$compiler" new client
cd client
cp ../portable.tkl ../broken.tkl
printf '\377' | dd of=../broken.tkl bs=1 seek="$(($(wc -c <../broken.tkl)-1))" conv=notrunc 2>/dev/null
if "$compiler" add ../broken.tkl; then exit 1; fi
"$compiler" add ../portable.tkl
"$compiler" add ../legacy.tkl
cat > src/main.tk <<'CLIENT'
use arithmetic
use portable as p
use portable as q
fn observe(): i32 {
    print("once")
    return 32
}
fn main(): i32 {
    if p.answer() != arithmetic.package_answer() or q.mask(19) != 3 { return 1 }
    if q.mask(observe()) != 0 { return 2 }
    return 0
}
CLIENT
"$compiler" build -o ../plain
"$compiler" build --lto --explain-opt -o ../merged > ../report
grep '1 opaque' ../report
grep -E -- '--lto .*: [1-9]' ../report
"$compiler" build --whole-program --lto --release -o ../whole
for file in ../plain ../merged ../whole; do
    "$file" > ../output
    printf 'once\n' | cmp - ../output
    nm "$file" | grep -E ' T unused$'
done
