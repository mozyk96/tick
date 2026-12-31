#!/bin/bash
# Primary targets, including Wine-hosted linking. Run from the repository root.
set -euo pipefail
cd "$(dirname "$0")/.."
export WIN_CC="${WIN_CC:-x86_64-w64-mingw32-gcc}" WINE="${WINE:-wine}"
corpora=$(realpath -m "$1")
python3 -B bootstrap/release_preflight.py "$corpora"
mkdir -p build
out=$(mktemp -d "$PWD/build/release.XXXXXX")
echo "Verification output in $out"
export TICK_RELEASE_OUT="$out"
sh bootstrap/bootstrap.sh -o "$out/tick"
c=$out/tick
"$c" check bootstrap/compiler.tk
"$c" --version
for fixture in lexer syntax_expr syntax_program lower_body; do
    "$c" run "bootstrap/${fixture}_conformance.tk" --release
done
bootstrap/verify_1x_sdk.sh "$c"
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
    python3 -B experiments/safety-synthesis/real/replay_tick.py "$c" --require-frozen &&
    (cd experiments/safety-synthesis/real && python3 -B -m unittest discover -s tests) &&
    (cd experiments/safety-synthesis && python3 -B -m unittest test_model)
}
run_suite native env TICK="$c" TICK_TEST_WIN64_LINKER="$WIN_CC" TICK_TEST_WIN64_RUNNER="$WINE" python3 -B tests/run_tests.py
run_suite rc1 bootstrap/verify_rc1.sh "$c"
run_suite linux bootstrap/verify_linux_bootstrap.sh "$c"
run_suite windows env CC="$WIN_CC" bootstrap/verify_windows_bootstrap.sh "$c"
run_suite compiler bootstrap/verify_compiler_phase.sh "$c"
run_suite memory python3 -B bootstrap/verify_native_memory.py "$c"
run_suite kernel_module python3 -B bootstrap/verify_kernel_module.py "$c"
run_suite kernel_boot bootstrap/verify_kernel_boot.sh "$c"
run_suite wayland env TICK="$c" python3 -B bootstrap/verify_tlgp_wayland.py
# Release validation requires a live Wayland session and a physical GPU.
# A shader-only check or a skipped ICD is not a passing graphics gate.
run_suite vulkan env TICK="$c" python3 -B bootstrap/verify_tlgp_vulkan.py --require-hardware --window
# Wine is useful for a compatibility run but is not native Windows proof.
run_suite directx_compat env TICK="$c" TICK_TEST_WIN64_RUNNER="$WINE" python3 -B bootstrap/verify_tlgp_directx.py --require-runtime --require-hardware --window
run_suite tss safety
run_suite sdk bootstrap/verify_sdk.sh "$c" "$corpora"
status=0
for pid in "${pids[@]}"; do wait "$pid" || status=1; done
if ((status)); then exit 1; fi
tail -1 "$out/native.log"
tail -2 "$out/linux.log"
tail -3 "$out/windows.log"
grep -E '^(TOML|JSON|HTTP|Tick HTTPS)' "$out/sdk.log"
cat "$out/memory.log" "$out/tss.log"
printf "%s\n" "Linux-hosted gates passed; native Windows and kernel runtime verification remain separate release requirements."
