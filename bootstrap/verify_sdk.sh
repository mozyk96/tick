#!/bin/bash
# Run after building a Linux x86-64 Tick compiler. External inputs stay out of Git.
set -euo pipefail
cd "$(dirname "$0")/.."
compiler=$(realpath "$1")
corpora=$(realpath "$2")
stunnel=$(command -v "${STUNNEL:-stunnel}")
: "${WIN_CC:=x86_64-w64-mingw32-gcc}" "${WINE:=wine}" "${WIN_CURL:?set WIN_CURL to a Windows curl executable}"
export TICK_STDLIB=$PWD/stdlib
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
printf 'fn main() {  \r\n\tprint(" a ") \t\r}\r' > "$work/input.tk"
printf 'fn main() {\n    print(" a ")\n}\n' > "$work/want.tk"
if "$compiler" fmt "$work/input.tk" --check; then exit 1; fi
"$compiler" fmt "$work/input.tk" | cmp - "$work/want.tk"
for src in stdlib/*.tk bootstrap/*.tk examples/*.tk tests/*.tk; do
    "$compiler" fmt --check "$src"
done
cat > "$work/escape.tk" <<'TK'
use std.file as fs
fn main(): i32 {
    let mut stream = fs.open("data.txt") else error cause { return 1 }
    let copy = stream
    return 0
}
TK
if "$compiler" check "$work/escape.tk" > "$work/negative" 2>&1; then exit 1; fi
grep -F 'error[E223]' "$work/negative"
for fixture in json toml; do
    "$compiler" build "bootstrap/stdlib_${fixture}_conformance.tk" --release -o "$work/$fixture"
    "$work/$fixture"
done
python3 bootstrap/verify_formats.py "$work" "$corpora"
for target in linux windows; do
    runner=() flags=() http=() suffix=
    if [[ $target == windows ]]; then
        runner=("$WINE")
        export TICK_LINKER=$WIN_CC
        flags=(--target x86_64-pc-windows-gnu)
        http=(--wine "$(command -v "$WINE")" --curl "$WIN_CURL")
        suffix=.exe
    fi
    # GUI runners require a linked native backend and a desktop session;
    # verify_tlgp_wayland/directx cover them separately.
    for src in examples/{generics,glide,glide_check,hello,http,inspect,methods,streams}.tk bootstrap/stdlib_http_conformance.tk; do
        binary="$work/$(basename "$src" .tk)$suffix"
        "$compiler" build "$src" --release "${flags[@]}" -o "$binary"
        case $src in
            examples/http.tk|bootstrap/stdlib_http_conformance.tk) ;;
            examples/streams.tk) "${runner[@]}" "$binary" examples/hello.tk ;;
            examples/glide.tk) "${runner[@]}" "$binary" examples/interface.gld "$work/glide-$target.ppm" ;;
            examples/glide_check.tk) "${runner[@]}" "$binary" examples/window.gld ;;
            *) "${runner[@]}" "$binary" ;;
        esac
    done
    for src in examples/{freestanding,raw_freestanding}.tk; do
        "$compiler" emit-library-object "$src" "$work/$(basename "$src" .tk)-$target.o" "${flags[@]}"
    done
    python3 bootstrap/verify_http.py "$work/stdlib_http_conformance$suffix" \
        --example "$work/http$suffix" --stunnel "$stunnel" "${http[@]}"
done
