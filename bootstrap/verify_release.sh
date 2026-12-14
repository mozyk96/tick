#!/bin/bash
# Primary targets, including Wine-hosted linking. Run from the repository root.
set -euo pipefail
cd "$(dirname "$0")/.."
: "${WIN_TICK_LINKER:?set to a Win64 GNU-compatible linker path}"
export WIN_CC="${WIN_CC:-x86_64-w64-mingw32-gcc}" WINE="${WINE:-wine}"
corpora=$(realpath "$1")
mkdir -p build
out=$(mktemp -d "$PWD/build/release.XXXXXX")
echo "Verification output in $out"
export TICK_RELEASE_OUT="$out"
cargo fmt --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
target/debug/tick check bootstrap/compiler.tk
target/debug/tick build bootstrap/compiler.tk --release -o "$out/tick"
c=$out/tick
"$c" --version
for fixture in lexer syntax_expr syntax_program lower_body; do
    "$c" run "bootstrap/${fixture}_conformance.tk" --release
done
# Keep each suite's output together. Every exit code contributes to the gate.
pids=()
run_suite() {
    local name=$1
    shift
    ("$@" > "$out/$name.log" 2>&1 && echo "$name passed" || {
        echo "$name failed" >&2
        tail -40 "$out/$name.log" >&2
        exit 1
    }) &
    pids+=("$!")
}
safety() {
    python3 -B experiments/safety-synthesis/real/replay_tick.py "$c" &&
    (cd experiments/safety-synthesis/real && python3 -B -m unittest discover -s tests) &&
    (cd experiments/safety-synthesis && python3 -B -m unittest test_model)
}
run_suite rc1 bootstrap/verify_rc1.sh "$c"
run_suite linux bootstrap/verify_linux_bootstrap.sh "$c"
run_suite windows env CC="$WIN_CC" bootstrap/verify_windows_bootstrap.sh "$c"
run_suite compiler bootstrap/verify_compiler_phase.sh "$c"
run_suite memory python3 -B bootstrap/verify_native_memory.py "$c"
run_suite tss safety
run_suite sdk bootstrap/verify_sdk.sh "$c" "$corpora"
status=0
for pid in "${pids[@]}"; do wait "$pid" || status=1; done
if ((status)); then exit 1; fi
tail -2 "$out/linux.log"
tail -3 "$out/windows.log"
grep -E '^(TOML|JSON|HTTP|Tick HTTPS)' "$out/sdk.log"
cat "$out/memory.log" "$out/tss.log"
