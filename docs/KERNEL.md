# Tick kernel development — experimental in Tick 1.2.0

[Українською](#українська-версія)

The Tick 1.2.0 SDK includes this experimental AMD64 target.
The 1.1.4 seed remains available for recovery. Build the native
compiler from this checkout on x86-64 Linux:

```sh
sh bootstrap/bootstrap.sh --dev
export TICK_STDLIB="$PWD/stdlib"
build/tick --help
```

## Build a kernel ELF

Create a separate source file, for example `kernel.tk`:

```tick
export "C" fn kernel_main() {
}
```

This empty entry is intentionally not an operating system. You write the
kernel, memory management, interrupts, scheduler and drivers yourself.

```sh
build/tick build-kernel kernel.tk kernel.elf
```

The command requires an AMD64 GNU compiler driver (`cc`) and GNU `ld`.
It emits a non-relocatable higher-half ELF64 executable using a minimal
Limine base revision 3 entry adapter and a 64 KiB initial stack. It never
writes to your disks, EFI partition, bootloader configuration, or existing
output file. Choose a new filename for a second build, or remove only your
previous generated output when ready.

The output is an ELF, not an ISO, bootable disk, or Linux module. Use a
separate VM disk or ISO with a compatible Limine installation. Consult the
[Limine protocol specification](https://github.com/limine-bootloader/limine-protocol/blob/trunk/PROTOCOL.md)
for configuring boot requests and understanding the machine state at entry.
For example, QEMU can boot an independently prepared BIOS-compatible ISO
using `qemu-system-x86_64 -cdrom kernel-test.iso -m 256M -serial stdio`.
For UEFI, configure an appropriate OVMF firmware image as well. Never use
your physical system disk as the QEMU disk. Boot and privileged execution
have **not** been verified in the current environment.

Alternatively, scaffold an empty project:

```sh
tick new-kernel my-os
cd my-os
tick build-kernel
```

This creates `kernel.tk` and `limine.conf`; it does not install Limine or
make an ISO. The default output is `kernel.elf`.

For custom linker/entry work, use the object workflow instead:

```sh
build/tick emit-kernel-object kernel.tk kernel.o
# Equivalent:
build/tick emit-library-object kernel.tk kernel.o --target x86_64-none
```

These emit an object without Linux process startup or libc. Your linker
must provide the actual entry and any required SDK bridge symbols. The
default entry requires exactly `export "C" fn kernel_main()`; it checks
the Limine base revision, disables interrupts, clears the direction flag,
installs an aligned stack and calls that function. If it returns, the CPU
halts. An optional initial ring-0 GDT/IDT adapter is provided below; there is no paging manager. The boot SDK supplies the borrowed Limine memory map, HHDM offset and framebuffer. Do not reclaim bootloader memory before implementing the proper
protocol and managing the mappings.

## The target is distinct from Linux

```tick
const IS_KERNEL = target.os == baremetal

fn page_size(): usize {
    if target.arch == x86_64 and target.os == baremetal {
        return 4096
    }
    return 0
}
```

The experimental object mode selects AMD64, generic CPU, and
`target.os == baremetal` (not Linux or Windows). It accepts integer and
boolean calculations, fixed integer arrays, checked optional results,
integer-only records, compatible direct calls and selected SDK operations.
It rejects floating-point/managed text, growable arrays, indirect calls,
unapproved external calls, hosted I/O and opaque package dependencies.
The backend checks external relocations before publishing the object.

The registered SDK hardware calls are trusted boundaries. They are
permitted only from their actual SDK imports; arbitrary user declarations
with the same symbol names are rejected. The SDK and native bridge sources
must be trusted. Kernel hardware privileges and valid mappings cannot be
proven from integer types alone. The compiler does not prove absence of
stack overflow or arbitrary data races. No unchecked language block or
`unsafe` keyword is introduced.

## Physical and virtual addresses

```tick
use std.mem.address

fn page_base(value: u64): u64? {
    let physical = address.physical(value,48) else { return none }
    let page = physical.align_down(4096) else { return none }
    return some(page.bits())
}
```

`Physical` and `Virtual` are different nominal types. Construct them via
`address.physical(value,width)` and `address.virtual(value,width: 48)`.
The physical width must match CPUID; virtual width is 48 or 57 depending
on the actual paging mode. Constructors reject invalid representations.
Methods:

| Method | Result |
| --- | --- |
| `bits()` | The numeric representation without memory access |
| `offset(bytes)` | Checked addition, rejecting overflow and invalid addresses |
| `align_down(alignment)` | Align downward, or none on invalid alignment |
| `align_up(alignment)` | Align upward, or none on invalid alignment/overflow |

Alignments must be nonzero powers of two. Virtual operations reject
crossing the noncanonical address hole. None of these operations maps,
allocates, pins, or grants access to memory.

## Mapped RAM and device access

The existing `std.mem.raw` API has concise receiver syntax:

```tick
use std.mem.raw

fn write_word(mapped: usize): bool {
    let region = raw.assume_mapped(mapped,16,writable: true) else { return false }
    return region.write32(4,42)
}
```

Offsets are **bytes**. The region operations check bounds, natural
alignment, overflow and access mode before touching memory. Reads return
optional values; writes return a success boolean. `subregion` cannot
upgrade a read-only region. Reads and writes use the bridge's exact-width
volatile operations. Atomics must refer to appropriately aligned,
cacheable ordinary RAM, not device memory. Mapping, lifetime, MMIO ordering
and freedom from aliasing/races remain the kernel's responsibility.

`raw.syscall6` returns none under the bare-metal target. The hardware-only
link omits the Linux syscall bridge entirely.

## Indexed memory and boot information

```tick
use std.mem.raw

fn store(region: raw.Region): bool {
    let words = raw.words32(region,4,writable: true) else { return false }
    return words.write(3,42)
}
```

`words8/16/32/64` derive bounded typed views, with optional byte offset and
explicit write access. Read/write indices are **elements**, not bytes.
`std.bits.wide.extract(value,start,width)` and `insert(value,field,start,width)`
check 64-bit field boundaries and reject truncation.

```tick
use std.boot.limine

fn paint(): bool {
    let screen = limine.framebuffer() else { return false }
    return screen.pixel(10,10,0,120,255)
}
```

`memory_map()` returns an optional map with `length()` and
`entry(index)`. Each entry exposes `address()`, `length()`, `type_id()`
and `usable()`. Only Limine type 0 is identified as usable.
`direct_map_offset()` returns the reported HHDM offset, not a proof that
arbitrary physical memory has a mapping. `framebuffer(index: 0)` accepts
32-bit RGB displays with distinct 8-bit channels, validates pitch/ranges,
and exposes `width()`, `height()` and checked `pixel(x,y,r,g,b)`.
Unsupported formats, missing boot replies and invalid indices return none
or false. Bootloader-provided pointers are trusted; these borrowed handles
are invalid after reclaiming the bootloader memory, changing mappings or
reconfiguring the display. Do not use them concurrently without synchronization.
These APIs have synthetic host fixtures, not verified hardware boot.

## CPU primitives

`use std.sys.kernel` provides `flags`, `irq_save`, `irq_restore`,
`port_read8/16/32`, `port_write8/16/32`, `fault_address`,
`invalidate_page`, `pause` and `halt`. Most require kernel privileges;
do not execute them in a normal Linux process. Restore an interrupt token
on the same logical CPU. `halt()` does not return until a wake event;
with interrupts disabled it can halt indefinitely.

`use std.cpu.native as cpu` also provides checked CPUID leaf queries,
XCR0 and timestamp-counter reads, and `cpu.address_widths()` for the
processor's maximum supported physical and linear address widths. These
are not necessarily the active paging-mode widths.

## Run the kernel in a temporary VM

Install compatible Limine BIOS files and the `limine`, `xorriso` and
`qemu-system-x86_64` commands. Set `TICK_LIMINE_DIR` if the files are not
in `/usr/share/limine`. Then run:

```sh
tick run-kernel
```

The command creates a temporary BIOS ISO, uses a fixed default Limine
configuration, runs QEMU without a host disk, and cleans up on exit.
The regular `build-kernel` command still produces a separate ELF and
does not overwrite it. The runner has a mock-tool integration test;
a real runtime gate is `sh bootstrap/verify_kernel_boot.sh build/tick`.
Missing tools or an unsuccessful VM exit fail that gate.

## Initial interrupts and static state

```tick
use std.sys.interrupt
use std.sys.state

export "C" fn kernel_main() {
    let _ = interrupt.install()
    interrupt.breakpoint()
}

export "C" fn kernel_interrupt(vector: u64, error: u64, ip: u64): bool {
    if vector != 3 { return false }
    let counter = state.cell(0) else { return false }
    let _ = counter.add(1)
    return true
}
```

The optional handler has an exact checked C ABI; true resumes, false
stops with a vector/error/RIP report on QEMU debug port 0xe9. The adapter
saves all integer registers, clears DF for Tick and installs a simple
ring-0 GDT and IDT. It leaves IF disabled. This is **not** a complete IRQ
subsystem: no PIC/APIC programming, scheduling, TSS/IST, user transitions,
nested IRQs, dedicated exception stacks or SMP setup. Do not enable
hardware IRQs until implementing controller setup and acknowledgements.
Only the initial BSP context is supported; do not reclaim the boot
GDT while other CPUs depend on it. No source-line mapping yet.

`state.cell(index)` accesses one of 512 zero-initialized persistent
atomic u64 cells in the kernel ELF, with checked bounds and load/exchange/
add/compare_exchange. Allocate indices explicitly; unrelated callers
must not reuse a slot by accident. This is not arbitrary language-level
static variables, and compound invariants still need locking.

## Device registers

`std.mem.mmio.register8/16/32/64(region,offset,readable: true,writable: false)`
provides a single exact-width register with `read()` and `write(value)`.
It enforces bounds, alignment, inherited write permission and the declared
read permission. The caller supplies a correctly mapped device region
and device-specific ordering. No automatic read-modify-write is performed,
because hardware registers can have side effects.

## Paging and firmware helpers

- `std.mem.paging.indices` computes 4/5-level virtual indices.
- `page_entry` checks 4 KiB frame alignment and physical width, encodes
  present/write/user/NX flags; NX requires enabled hardware support.
  It does not modify page tables or establish mapping ownership.
- `std.sys.pci.config_address` constructs a validated CF8 address;
  `identity` decodes a vendor/device dword. Actual port access and
  serialization of CF8/CFC remain kernel duties.
- `std.boot.limine.rsdp_physical` returns the Limine base-revision-3
  physical RSDP address; the kernel must map it before reading.
- `std.sys.acpi.root` and `header` validate bounded mapped RSDP and SDT
  structures and their checksums; no AML interpreter or device discovery.

The bare-metal backend still has no general typed pointers, arbitrary
static declarations, allocator integration or DWARF. Real boot and
privileged ABI tests must pass before the kernel target can be considered stable.

## Українська версія

Це **експериментальна підтримка ядра** у Tick 1.2.0; реальне завантаження ще не підтверджено.

Збери компілятор:

```sh
sh bootstrap/bootstrap.sh --dev
export TICK_STDLIB="$PWD/stdlib"
```

Створи власний файл `kernel.tk`:

```tick
export "C" fn kernel_main() {
}
```

Збери ELF однією командою:

```sh
build/tick build-kernel kernel.tk kernel.elf
```

Потрібні `cc` та `ld`. Команда створює ELF для Limine, а не ISO.
Точка входу встановлює стек і викликає твою функцію `kernel_main`.
Якщо файл результату вже існує, команда не перезаписує його.
Завантажувач та реальні диски вона не змінює.

`emit-kernel-object` створює лише об'єктний файл, якщо ти хочеш
сам написати точку входу або налаштувати власний linker script.

У цьому режимі `target.os == baremetal`. Звичайний Linux API,
динамічні масиви, керований текст і числа з рухомою комою заборонені.
Доступ до пам'яті залишається контрольованим, без блоків `unsafe`.

### Адреси

```tick
use std.mem.address

fn page_base(value: u64): u64? {
    let addr = address.physical(value,48) else { return none }
    let page = addr.align_down(4096) else { return none }
    return some(page.bits())
}
```

- `physical` та `virtual` — різні типи адрес.
- `offset` додає байти з перевіркою переповнення.
- `align_up` та `align_down` приймають вирівнювання, яке є степенем двійки.
- `bits` повертає число, але не дає дозволу читати пам'ять.
- Ширина фізичної адреси має відповідати CPUID, віртуальної — режиму paging.

### Пам'ять

```tick
use std.mem.raw

fn store(mapped: usize): bool {
    let region = raw.assume_mapped(mapped,16,writable: true) else { return false }
    return region.write32(4,42)
}
```

`assume_mapped` — явно довірена межа: ядро має забезпечити справжнє
відображення, дозволи й час життя пам'яті. Tick перевіряє межі, типи,
вирівнювання, переповнення та права запису в області. Він не може
сам довести дійсність довільного відображення чи відсутність гонок.
Читай через `region.read8/16/32/64(offset)`, записуй через
`region.write8/16/32/64(offset,value)`. Зміщення в байтах.

### Старт проєкту, буфер пам'яті та інформація завантажувача

```sh
tick new-kernel my-os
cd my-os
tick build-kernel
```

Створюються тільки `kernel.tk` та `limine.conf`. Компілятор генерує
`kernel.elf`, не ISO; Limine встановлюється окремо.

`raw.words8/16/32/64(region,count,offset: 0,writable: false)` —
типізовані області: `read(index)`, `write(index,value)`, `length()`.
Індекс вимірюється в елементах, а не байтах.

`std.bits.wide.extract(value,start,width)` та
`insert(value,field,start,width)` перевіряють межі 64-бітних полів.

`use std.boot.limine`:
- `memory_map()` → карта RAM; `map.entry(i)` → адреса, довжина, тип, `usable()`.
- `direct_map_offset()` → зміщення HHDM, не доказ відображення довільної адреси.
- `framebuffer()` → підтримуваний 32-бітний RGB-екран, `screen.pixel(x,y,r,g,b)`.

Усі відповіді можуть бути відсутніми. Довірені адреси від Limine дійсні
лише поки збережено відповідні відображення та пам'ять завантажувача.
API перевірено на синтетичних структурах, але не в реальному завантаженні.

### Процесор

`use std.sys.kernel` дає керування портами, прапорами, перериваннями,
інвалідацією сторінок, `pause()` та `halt()`. Привілейовані операції
працюють тільки з відповідними правами процесора. Не викликай їх у
звичайній Linux-програмі. `std.cpu.native` дає CPUID та
`address_widths()` — максимальні ширини адрес, які підтримує CPU.

Для першого власного ядра використовуй окремий образ у QEMU.
`tick run-kernel` збирає тимчасовий BIOS ISO й запускає QEMU.
Потрібні Limine, xorriso та QEMU; шлях до файлів Limine задається
`TICK_LIMINE_DIR`. Реальне завантаження перевіряється окремим
`bootstrap/verify_kernel_boot.sh`, а не підміною QEMU.

`std.sys.interrupt.install()` встановлює початкові GDT/IDT, залишаючи
IRQ вимкненими. Обробник `export "C" fn kernel_interrupt(vector: u64,
error: u64, ip: u64): bool` повертає true для продовження або false
для зупинки з діагностикою vector/error/RIP. Потрібні власні PIC/APIC,
EOI, TSS/IST та SMP; точних номерів рядків ще немає.

`std.sys.state.cell(i)` — 512 атомарних статичних u64-комірок,
з перевіркою індексу. Це не довільний синтаксис статичних змінних.
`std.mem.paging` дає перевірене кодування 4 KiB PTE та індекси;
`std.sys.pci` — адреса PCI config та ідентифікатори;
`std.sys.acpi` — заголовки й контрольні суми RSDP/SDT,
а `limine.rsdp_physical()` — фізична адреса RSDP.
`std.mem.mmio.register8/16/32/64` — окремі регістри з `read()` та
`write(value)`, перевіркою меж і прав, без автоматичного read-modify-write.
Відображення сторінок та драйвери пишеш ти.

Справжнє завантаження, GDB, власні алокатори, довільні статичні змінні,
повноцінні вказівники та нативний inline ASM ще не перевірені або не завершені.
Не тестуй цей експериментальний ELF на реальному ноутбуці до VM-перевірки.

Помилки `E_KERNEL_TYPE` означають непідтримуваний тип;
`E_KERNEL_OPERATION` — неприпустиму операцію; `E_KERNEL_EXTERNAL` —
непідтримуваний зовнішній символ; `E_KERNEL_ENTRY` — неправильну точку
входу; `E_KERNEL_LINK` — помилку асемблювання чи компонування.
