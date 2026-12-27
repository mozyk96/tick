#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
c=$(realpath "${1:-bin/tick}")
export TICK_STDLIB=$PWD/stdlib
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
"$c" run bootstrap/stdlib_11_conformance.tk --release
for test in 'native_bits<u16>() == 32' 'arg_count() == 0'; do
    echo "fn main() { let _ = static_assert($test) }" > "$d/fail.tk"
    if "$c" check "$d/fail.tk" > "$d/error" 2>&1; then exit 1; fi
    grep -F E_STATIC "$d/error"
done
"$c" completions bash | bash -n
if command -v zsh >/dev/null; then "$c" completions zsh | zsh -n; fi
if command -v fish >/dev/null; then "$c" completions fish | fish -n; fi
"$c" completions fish | grep -F __fish_use_subcommand
cat > "$d/effects.tk" <<'TK'
fn sample(): u32 {
    print("called")
    return 12
}
fn main(): i32 {
    let answer = u32(0) + (u32(1) * sample())
    return if answer == 12 { 0 } else { 1 }
}
TK
"$c" build "$d/effects.tk" --release -o "$d/effects"
test "$("$d/effects")" = called
bash bootstrap/verify_registry.sh "$c"
