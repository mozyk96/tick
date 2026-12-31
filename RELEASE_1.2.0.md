# Tick 1.2.0 — native kernel development SDK

This Linux x86-64 SDK release adds an **experimental** AMD64 bare-metal
target. The regular SDK update channel is used; the kernel target is not a
production-ready or verified boot environment.

- Native integer-only kernel objects and higher-half Limine ELF output.
- `tick new-kernel`, `tick build-kernel`, `tick run-kernel` (temporary BIOS ISO).
- Checked physical/virtual addresses, indexed memory, MMIO, bit fields and
  page-table encoders.
- Limine boot memory map, direct map offset, framebuffer and physical RSDP.
- CPUID, initial GDT/IDT adapter, checked interrupt handler ABI, bounded
  static atomic state cells, PCI configuration encoding and ACPI validation.
- VM fault diagnostics report vector, error code and instruction pointer.

No unsafe language block is introduced. The trusted hardware/firmware
boundary still requires correct mappings, lifetimes, permissions and
synchronization. General static declarations, complete IRQ/SMP/user-mode
support, DWARF/source-line diagnostics and real boot verification are
unfinished. Do not use the experimental kernel target on physical hardware
until verified in a VM.

Full cross-platform, hardware graphics, and kernel runtime release gates
have not passed in this environment. No new Windows binary is published.
See [kernel guide](docs/KERNEL.md) and [known issues](KNOWN_ISSUES.md).

Update managed Linux installations with `tick --update`; previous SDK
generations can be restored with `tick --update --rollback`.
Libraries remain independently versioned.
