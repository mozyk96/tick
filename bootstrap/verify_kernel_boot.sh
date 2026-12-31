#!/bin/sh
# Real VM release gate. Missing QEMU/Limine is a failure, not a skip.
set -eu
root=$(CDPATH= cd "$(dirname "$0")/.." && pwd)
compiler=$(realpath "${1:-$root/build/tick}")
export TICK_STDLIB="$root/stdlib"
export TICK_KERNEL_BOOT_TEST=1
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
cat > "$work/kernel.tk" <<'TICK'
use std.boot.limine
use std.sys.interrupt
use std.sys.state
use std.sys.kernel

export "C" fn kernel_interrupt(vector: u64, error: u64, ip: u64): bool {
    if vector != 3 or error != 0 or ip == 0 { return false }
    let cell = state.cell(0) else { return false }
    let previous = cell.exchange(42) else { return false }
    return previous == 0
}

export "C" fn kernel_main() {
    let map = limine.memory_map() else { return }
    if map.length() == 0 { return }
    let _offset = limine.direct_map_offset() else { return }
    let cell = state.cell(0) else { return }
    let initial = cell.load() else { return }
    if initial != 0 or not interrupt.install() { return }
    interrupt.breakpoint()
    let value = cell.load() else { return }
    if value != 42 { return }
    kernel.port_write32(0xf4,16)
}
TICK
set +e
timeout --kill-after=5s 60s "$compiler" run-kernel "$work/kernel.tk" > "$work/output" 2>&1
status=$?
set -e
cat "$work/output"
if [ "$status" != 33 ]; then
    echo "kernel boot verification FAILED (expected QEMU debug-exit status 33, got $status)" >&2
    exit 1
fi
echo "kernel boot verification passed (Limine map/HHDM, GDT/IDT, INT3 and atomic state)"
