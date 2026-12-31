#!/bin/sh
# BIOS-only VM runner; never attaches a host disk or writes a boot sector to it.
set -eu
die() { echo "error[E_KERNEL_VM]: $*" >&2; exit 1; }
[ "$#" = 1 ] || die "expected ELF"
[ -f "$1" ] || die "missing kernel ELF"
limine_dir=${TICK_LIMINE_DIR:-/usr/share/limine}
for asset in limine-bios.sys limine-bios-cd.bin; do
    [ -f "$limine_dir/$asset" ] || die "missing $limine_dir/$asset; set TICK_LIMINE_DIR to compatible Limine files"
done
for command in xorriso limine qemu-system-x86_64; do
    command -v "$command" >/dev/null 2>&1 || die "install $command"
done
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
mkdir -p "$work/iso/boot/limine"
cp -- "$1" "$work/iso/boot/kernel.elf"
cp -- "$limine_dir/limine-bios.sys" "$limine_dir/limine-bios-cd.bin" "$work/iso/boot/limine/"
cat > "$work/iso/boot/limine/limine.conf" <<'CONFIG'
timeout: 0

/Tick kernel
    protocol: limine
    path: boot():/boot/kernel.elf
CONFIG
xorriso -as mkisofs -R -r -J -b boot/limine/limine-bios-cd.bin -no-emul-boot -boot-load-size 4 -boot-info-table "$work/iso" -o "$work/kernel.iso"
limine bios-install "$work/kernel.iso"
if [ "${TICK_KERNEL_BOOT_TEST:-0}" = 1 ]; then
    # Explicit test mode: deterministic headless VM with an exit-test device.
    qemu-system-x86_64 -m 256M -cdrom "$work/kernel.iso" -boot d -no-reboot -display none -serial none -debugcon file:/dev/stderr -device isa-debug-exit,iobase=0xf4,iosize=4
else
    qemu-system-x86_64 -m 256M -cdrom "$work/kernel.iso" -boot d -no-reboot -serial stdio -debugcon file:/dev/stderr
fi
