# Tick kernel development — experimental 1.2 development checkpoint

[Українською](#українська-версія)

This is an initial development checkpoint, not the Tick 1.2.0 release.
The existing 1.1.4 seed remains the recovery compiler. Build the development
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
halts. There is no IDT, paging manager, memory map handoff or panic handler
yet. Do not reclaim bootloader memory before implementing the proper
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

## CPU primitives

`use std.sys.kernel` provides `flags`, `irq_save`, `irq_restore`,
`port_read8/16/32`, `port_write8/16/32`, `fault_address`,
`invalidate_page`, `pause` and `halt`. Most require kernel privileges;
do not execute them in a normal Linux process. Restore an interrupt token
on the same logical CPU. `halt()` does not return until a wake event;
with interrupts disabled it can halt indefinitely.

The initial bare-metal backend is integer-only; it has no inline assembly
syntax, general typed pointers, interrupt ABI, kernel globals, allocator
integration or DWARF yet. Keep those gates open before releasing 1.2.0.

## Українська версія

Це **проміжна експериментальна версія**, а не готовий реліз 1.2.0.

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

### Процесор

`use std.sys.kernel` дає керування портами, прапорами, перериваннями,
інвалідацією сторінок, `pause()` та `halt()`. Привілейовані операції
працюють тільки з відповідними правами процесора. Не викликай їх у
звичайній Linux-програмі.

Для першого власного ядра використовуй окремий образ у QEMU.
Справжнє завантаження, IRQ, GDB, власні алокатори, статичні змінні,
повноцінні вказівники та нативний inline ASM поки не завершені.
Не тестуй цей експериментальний ELF на реальному ноутбуці до VM-перевірки.

Помилки `E_KERNEL_TYPE` означають непідтримуваний тип;
`E_KERNEL_OPERATION` — неприпустиму операцію; `E_KERNEL_EXTERNAL` —
непідтримуваний зовнішній символ; `E_KERNEL_ENTRY` — неправильну точку
входу; `E_KERNEL_LINK` — помилку асемблювання чи компонування.
